//! Run the program in the directory `RASCAL_STANDALONE`. scripts/compile-standalone.sh
//! builds this file. The output and the exit status are those of `rascal FILE.rsc`.
use rascal_wasm_interpreter::{Diagnostic, Evaluation, ModuleSource, Session};

const PROGRAM: &str = include_str!(concat!(env!("RASCAL_STANDALONE"), "/program.json"));
const MODULES: &[u8] = include_bytes!(concat!(env!("RASCAL_STANDALONE"), "/modules.gz"));
const COMMAND_SOURCE: &str = "cli:///run";

/// The build makes this record.
#[derive(serde::Deserialize)]
struct Embedded {
    nullary_main: bool,
    sources: Vec<ModuleSource>,
}
struct Program {
    session: Session,
    nullary_main: bool,
    sources: Vec<ModuleSource>,
}
impl Program {
    fn new() -> Self {
        let mut session = Session::new();
        #[cfg(not(target_arch = "wasm32"))]
        session.set_native_file_access(true);
        session
            .load_prepared_modules(MODULES)
            .expect("The build made the modules.");
        let Embedded {
            nullary_main,
            sources,
        } = serde_json::from_str(PROGRAM).expect("The build made the program.");
        Self {
            session,
            nullary_main,
            sources,
        }
    }
    fn evaluate(&mut self, code: &str) -> (Evaluation, Option<String>) {
        let entry = self.sources[0].source.clone();
        let result = self.session.evaluate_workspace_with_interrupt(
            COMMAND_SOURCE,
            code,
            &entry,
            &self.sources,
            &|| false,
        );
        (result.result, result.module.map(|module| module.name))
    }
}
fn message(error: &Diagnostic) -> String {
    let at = &error.location;
    format!(
        "{} {} at {}:{}:{}",
        error.kind, error.message, at.source, at.begin.line, at.begin.column
    )
}
/// The value of `main` is the exit status if it is an integer. Other values are output.
fn status(value: &str) -> Option<u8> {
    let (negative, digits) = match value.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, value),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // The process exit status uses the low byte.
    let low = digits.bytes().fold(0u8, |low, digit| {
        low.wrapping_mul(10).wrapping_add(digit - b'0')
    });
    Some(if negative { low.wrapping_neg() } else { low })
}
fn call(module: &str, arguments: Option<&[String]>) -> String {
    let mut code = String::new();
    for part in module.split("::") {
        code += &format!("\\{}::", part.trim_start_matches('\\'));
    }
    code += "\\main(";
    if let Some(arguments) = arguments {
        let arguments: Vec<_> = arguments
            .iter()
            .map(|argument| {
                let escape = |c: char| match c {
                    '"' | '\\' | '<' | '>' | '\'' => format!("\\{c}"),
                    c if c.is_control() || (c.is_whitespace() && c != ' ') => {
                        format!("\\U{:06X}", u32::from(c))
                    }
                    c => c.into(),
                };
                format!("\"{}\"", argument.chars().map(escape).collect::<String>())
            })
            .collect();
        code += &format!("[{}]", arguments.join(","));
    }
    code + ");"
}

/// Run the program. `write` gets the text for the standard output.
fn run(arguments: &[String], write: &mut dyn FnMut(&str)) -> Result<u8, String> {
    let mut program = Program::new();
    let (initialized, module) = program.evaluate("");
    write(&initialized.output);
    if let Some(error) = &initialized.diagnostic {
        return Err(message(error));
    }
    let module = module.ok_or("The entry module did not load.")?;
    let nullary = arguments.is_empty() && program.nullary_main;
    let (result, _) = program.evaluate(&call(&module, (!nullary).then_some(arguments)));
    write(&result.output);
    if let Some(error) = &result.diagnostic {
        return Err(message(error));
    }
    let Some(value) = result.value else {
        return Ok(0);
    };
    Ok(status(&value).unwrap_or_else(|| {
        write(&value);
        write("\n");
        0
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    use std::io::Write;
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut output = std::io::stdout().lock();
    let result = run(&arguments, &mut |text| {
        output
            .write_all(text.as_bytes())
            .expect("Write the output.");
    });
    output.flush().expect("Write the output.");
    match result {
        Ok(status) => status.into(),
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    #[link(wasm_import_module = "host")]
    extern "C" {
        /// Write text to the stream 1 (output) or 2 (error).
        fn write(stream: u32, text: *const u8, length: usize);
        fn exit(status: u32);
    }
    let write = |stream, text: &str| unsafe { write(stream, text.as_ptr(), text.len()) };
    let status = run(&[], &mut |text| write(1, text)).unwrap_or_else(|error| {
        write(2, &(error + "\n"));
        1
    });
    unsafe { exit(status.into()) };
}
