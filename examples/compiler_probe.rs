//! Run `main(arguments)` of a prepared workspace in one session, for example of the Rascal
//! checker. See experiments/compiler/checker/README.md.
use rascal_wasm_interpreter::{ModuleSource, Session};
use std::{env, fs, time::Instant};

#[derive(serde::Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
}

fn main() {
    let mut arguments = env::args().skip(1);
    let directory = arguments
        .next()
        .expect("Usage: compiler_probe DIRECTORY ARGUMENT...");
    let read = |name| fs::read(format!("{directory}/{name}")).unwrap();
    let start = Instant::now();
    let workspace: Workspace = serde_json::from_slice(&read("workspace.json")).unwrap();
    let mut session = Session::new();
    session.set_native_file_access(true);
    session
        .load_prepared_modules(&read("modules.prepared"))
        .unwrap();
    let mut evaluate = |source: &str, code: &str| {
        let evaluation = session.evaluate_workspace_with_interrupt(
            source,
            code,
            &workspace.active,
            &workspace.modules,
            &|| false,
        );
        print!("{}", evaluation.result.output);
        if let Some(error) = evaluation.result.diagnostic {
            let at = &error.location;
            eprintln!(
                "{} {} at {}:{}:{}",
                error.kind, error.message, at.source, at.begin.line, at.begin.column
            );
            std::process::exit(1);
        }
    };
    evaluate("probe:///start", "");
    eprintln!("start: {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
    // The arguments are paths and options without special characters.
    let arguments: Vec<_> = arguments.map(|text| format!("{text:?}")).collect();
    evaluate("cli:///run", &format!("main([{}]);", arguments.join(",")));
}
