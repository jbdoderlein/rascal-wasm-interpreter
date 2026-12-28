//! One session and owned transport buffers per worker.
//!
//! A compiled Salix application (D71) has the same interface as the interpreter, but it has no
//! module loader. `scripts/compile-standalone.sh --application` builds it.

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::Deserialize;

#[cfg(feature = "standalone")]
use crate::session::Application;
use crate::{
    Diagnostic, Evaluation, ModuleSource, ResourceError, ResourceReader, ResourceRequest, Session,
    Source, Span, MAX_RESOURCE_BYTES,
};

#[link(wasm_import_module = "host")]
extern "C" {
    fn interrupt_requested() -> u32;
    fn read_resource(uri: *const u8, length: usize) -> i32;
}

/// The number of evaluation steps between two requests to the host. A step takes much
/// less time than a request.
const INTERRUPT_STEPS: u32 = 32;

/// Read the interrupt flag at the first step of a command, and then at intervals.
fn interrupt_check() -> impl Fn() -> bool {
    let steps = std::cell::Cell::new(0);
    move || {
        let step = steps.get();
        steps.set((step + 1) % INTERRUPT_STEPS);
        step == 0 && unsafe { interrupt_requested() != 0 }
    }
}

thread_local! {static RESOURCE_RESULT:RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };}

struct WasmResourceReader;
impl ResourceReader for WasmResourceReader {
    fn read(
        &self,
        request: &ResourceRequest,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, ResourceError> {
        RESOURCE_RESULT.with(|result| result.borrow_mut().clear());
        if interrupt() {
            return Err(ResourceError::Interrupted);
        }
        let status = unsafe { read_resource(request.uri.as_ptr(), request.uri.len()) };
        let bytes = RESOURCE_RESULT.with(|result| std::mem::take(&mut *result.borrow_mut()));
        if interrupt() {
            return Err(ResourceError::Interrupted);
        }
        let message = || String::from_utf8_lossy(&bytes).into_owned();
        match status {
            0 => Ok(bytes),
            1 => Err(ResourceError::NotFound),
            2 => Err(ResourceError::Io(message())),
            3 => Err(ResourceError::Unsupported(if bytes.is_empty() {
                "No project resource reader is configured.".into()
            } else {
                message()
            })),
            4 => Err(ResourceError::Interrupted),
            5 => Err(ResourceError::Limit(message())),
            _ => Err(ResourceError::Io(
                "The resource host returned an invalid status.".into(),
            )),
        }
    }
}

/// Fill this separate result buffer from read_resource. Zero means the size exceeds the limit.
#[no_mangle]
pub extern "C" fn resource_result_resize(length: usize) -> *mut u8 {
    if length > MAX_RESOURCE_BYTES {
        return std::ptr::null_mut();
    }
    RESOURCE_RESULT.with(|result| {
        let mut result = result.borrow_mut();
        result.resize(length, 0);
        result.as_mut_ptr()
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    source: String,
    code: String,
    workspace: Option<Workspace>,
    #[serde(default, rename = "captureContent")]
    capture_content: bool,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum ContentOperation {
    Capabilities,
    Request {
        handle: String,
        path: String,
        #[serde(default)]
        parameters: BTreeMap<String, String>,
    },
    Dispose {
        handle: String,
    },
}

#[derive(Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
}

#[cfg(not(feature = "standalone"))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreparationRequest {
    source: String,
    code: String,
    workspace: Workspace,
    #[serde(default)]
    expected_modules: BTreeMap<String, String>,
}

struct Host {
    #[cfg(not(feature = "standalone"))]
    session: Session,
    #[cfg(feature = "standalone")]
    application: Application,
    input: Vec<u8>,
    output: Vec<u8>,
}
#[cfg(not(feature = "standalone"))]
impl Host {
    fn new() -> Self {
        let mut session = Session::new();
        session.set_resource_reader(WasmResourceReader);
        Self {
            session,
            input: Vec::new(),
            output: Vec::new(),
        }
    }
    fn session(&mut self) -> &mut Session {
        &mut self.session
    }
    fn evaluate(&mut self, request: Request) -> serde_json::Result<Vec<u8>> {
        // The host reads its atomic flag. This call does not access Rust memory.
        let interrupt = interrupt_check();
        if request.capture_content {
            serde_json::to_vec(
                &self.session.evaluate_content_with_interrupt(
                    &request.source,
                    &request.code,
                    request
                        .workspace
                        .as_ref()
                        .map(|w| (w.active.as_str(), w.modules.as_slice())),
                    &interrupt,
                ),
            )
        } else if let Some(workspace) = request.workspace {
            serde_json::to_vec(&self.session.evaluate_workspace_with_interrupt(
                &request.source,
                &request.code,
                &workspace.active,
                &workspace.modules,
                &interrupt,
            ))
        } else {
            serde_json::to_vec(&self.session.evaluate_with_interrupt(
                &request.source,
                &request.code,
                &interrupt,
            ))
        }
    }
}
#[cfg(feature = "standalone")]
impl Host {
    fn new() -> Self {
        let mut application = Application::new(
            include_bytes!(concat!(env!("RASCAL_STANDALONE"), "/image.bin")),
            include_str!(concat!(env!("RASCAL_STANDALONE"), "/application.txt")),
        );
        application
            .session()
            .set_resource_reader(WasmResourceReader);
        Self {
            application,
            input: Vec::new(),
            output: Vec::new(),
        }
    }
    fn session(&mut self) -> &mut Session {
        self.application.session()
    }
    fn evaluate(&mut self, request: Request) -> serde_json::Result<Vec<u8>> {
        if request.workspace.is_some() {
            return serde_json::to_vec(&Evaluation::error(Diagnostic::at(
                &Source::new(&request.source, &request.code),
                Span { start: 0, end: 0 },
                "UnsupportedFeature",
                "A compiled application contains its modules and cannot load a workspace.",
            )));
        }
        serde_json::to_vec(&self.application.start(
            &request.source,
            &request.code,
            request.capture_content,
            &interrupt_check(),
        ))
    }
}
thread_local! {static HOST:RefCell<Host> = RefCell::new(Host::new());}

/// The host must fill this buffer before evaluation. Resizing can grow Wasm memory.
#[no_mangle]
pub extern "C" fn repl_input_resize(length: usize) -> *mut u8 {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        host.input.resize(length, 0);
        host.input.as_mut_ptr()
    })
}

/// Evaluate the complete JSON request. Return the output buffer length.
#[no_mangle]
pub extern "C" fn repl_evaluate() -> usize {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let output = match serde_json::from_slice::<Request>(&host.input) {
            Ok(request) => host.evaluate(request),
            Err(error) => {
                let source = Source::new("repl:///transport", "");
                serde_json::to_vec(&Evaluation::error(Diagnostic::at(
                    &source,
                    Span { start: 0, end: 0 },
                    "InvalidRequest",
                    format!("The request must contain UTF-8 JSON source and code strings: {error}"),
                )))
            }
        };
        host.output = output.expect("The evaluation response can be encoded as JSON.");
        host.output.len()
    })
}

/// Load the prepared module artifact from the input buffer.
#[cfg(not(feature = "standalone"))]
#[no_mangle]
pub extern "C" fn module_load_prepared() -> usize {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let input = std::mem::take(&mut host.input);
        let error = host.session.load_prepared_modules(&input).err();
        host.output = serde_json::to_vec(&serde_json::json!({ "error": error }))
            .expect("The load result can be encoded as JSON.");
        host.output.len()
    })
}

/// Discover missing source without executing module initialization or commands.
#[cfg(not(feature = "standalone"))]
#[no_mangle]
pub extern "C" fn module_prepare() -> usize {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let result = match serde_json::from_slice::<PreparationRequest>(&host.input) {
            Ok(request) => host.session.prepare_workspace_with_interrupt(
                &request.source,
                &request.code,
                &request.workspace.active,
                &request.workspace.modules,
                &request.expected_modules,
                &interrupt_check(),
            ),
            Err(error) => crate::ModulePreparation {
                missing_modules: Vec::new(),
                diagnostic: Some(Diagnostic::at(
                    &Source::new("repl:///transport", ""),
                    Span { start: 0, end: 0 },
                    "InvalidRequest",
                    format!("The module preparation request is invalid: {error}"),
                )),
            },
        };
        host.output = serde_json::to_vec(&result).expect("Module preparation can be encoded.");
        host.output.len()
    })
}

/// Invoke a retained Content callback or manage its host attachment.
#[no_mangle]
pub extern "C" fn content_request() -> usize {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let output = match serde_json::from_slice::<ContentOperation>(&host.input) {
            Ok(ContentOperation::Capabilities) => serde_json::to_vec(&serde_json::json!({
                "interactiveContent": cfg!(feature = "browser-salix")
            })),
            Ok(ContentOperation::Request {
                handle,
                path,
                parameters,
            }) => {
                let interrupt = interrupt_check();
                serde_json::to_vec(
                    &host
                        .session()
                        .content_request_with_interrupt(&handle, &path, parameters, &interrupt),
                )
            }
            Ok(ContentOperation::Dispose { handle }) => {
                host.session().dispose_content(&handle);
                serde_json::to_vec(&serde_json::json!({ "disposed": true }))
            }
            Err(error) => serde_json::to_vec(&crate::ContentResult {
                response: None,
                output: String::new(),
                diagnostic: Some(Diagnostic::at(
                    &Source::new("content:///transport", ""),
                    Span { start: 0, end: 0 },
                    "InvalidRequest",
                    format!("The Content request is invalid: {error}"),
                )),
                retained: true,
            }),
        };
        host.output = output.expect("The Content response can be encoded as JSON.");
        host.output.len()
    })
}

/// Read the output before the next transport operation. Do not retain its pointer.
#[no_mangle]
pub extern "C" fn repl_output_ptr() -> *const u8 {
    HOST.with(|host| host.borrow().output.as_ptr())
}

#[cfg(not(feature = "standalone"))]
#[no_mangle]
pub extern "C" fn repl_reset() {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        host.session.reset();
        host.input.clear();
        host.output.clear();
    });
}
