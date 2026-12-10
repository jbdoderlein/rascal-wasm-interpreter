//! Measure module evaluation and Content requests through the public session API.
use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};
use serde::Deserialize;
use std::{cell::Cell, env, fs};
#[derive(Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
    #[serde(default, rename = "nativeFiles")]
    native_files: bool,
    #[serde(default, rename = "projectRoots")]
    project_roots: std::collections::BTreeMap<String, std::path::PathBuf>,
}
#[derive(Deserialize)]
struct ContentRequest {
    path: String,
    #[serde(default)]
    parameters: std::collections::BTreeMap<String, String>,
}
fn main() {
    let path = env::args().nth(1).expect("Supply a workspace JSON path.");
    let code = env::args().nth(2).unwrap_or_else(|| "main();".into());
    let workspace: Workspace =
        serde_json::from_str(&fs::read_to_string(&path).expect("Read the workspace."))
            .expect("Parse the workspace.");
    let session_start = std::time::Instant::now();
    let mut session = Session::new();
    session.set_native_file_access(workspace.native_files);
    let session_ms = session_start.elapsed().as_secs_f64() * 1000.0;
    if !workspace.project_roots.is_empty() {
        let base = std::path::Path::new(&path).parent().unwrap();
        let roots = workspace
            .project_roots
            .into_iter()
            .map(|(name, root)| (name, base.join(root)))
            .collect();
        session.set_resource_reader(ProjectFileReader::new(roots).expect("Open project roots."));
    }
    let polls = Cell::new(0usize);
    let interrupt = || {
        polls.set(polls.get() + 1);
        polls.get() > 150_000_000
    };
    let mode = env::args().nth(3);
    let capture = matches!(mode.as_deref(), Some("--content" | "--requests"));
    let evaluate_start = std::time::Instant::now();
    let result = if capture {
        session.evaluate_content_with_interrupt(
            "test:///workspace-probe",
            &code,
            Some((&workspace.active, &workspace.modules)),
            &interrupt,
        )
    } else {
        session.evaluate_workspace_with_interrupt(
            "test:///workspace-probe",
            &code,
            &workspace.active,
            &workspace.modules,
            &interrupt,
        )
    };
    let mut output = serde_json::json!({"result":result,"polls":polls.get(),"sessionMs":session_ms,"evaluateMs":evaluate_start.elapsed().as_secs_f64()*1000.0});
    if capture {
        let mut requests = Vec::new();
        if let Some(preview) = session.content_preview() {
            let calls: Vec<ContentRequest> = if mode.as_deref() == Some("--requests") {
                serde_json::from_str(
                    &fs::read_to_string(env::args().nth(4).expect("Supply a request JSON file."))
                        .unwrap(),
                )
                .unwrap()
            } else {
                ["/".to_owned(), format!("/{}/init", preview.application_id)]
                    .into_iter()
                    .map(|path| ContentRequest {
                        path,
                        parameters: Default::default(),
                    })
                    .collect()
            };
            for ContentRequest { path, parameters } in calls {
                let request_start = std::time::Instant::now();
                let before = polls.get();
                let response = session.content_request_with_interrupt(
                    &preview.handle,
                    &path,
                    parameters,
                    &interrupt,
                );
                let failed = response.diagnostic.is_some();
                requests.push(serde_json::json!({"path":path,"result":response,"ms":request_start.elapsed().as_secs_f64()*1000.0,"polls":polls.get()-before}));
                if failed {
                    break;
                }
            }
        }
        output["requests"] = serde_json::json!(requests);
        output["polls"] = serde_json::json!(polls.get());
    }
    println!("{}", serde_json::to_string_pretty(&output).unwrap());
}
