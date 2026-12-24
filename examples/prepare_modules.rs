//! Package step: parse a module workspace ahead of time (D58).

use rascal_wasm_interpreter::{prepare_module_artifact, ModuleSource};

#[derive(serde::Deserialize)]
struct Workspace {
    modules: Vec<ModuleSource>,
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let input = arguments.next().expect("Supply the workspace path.");
    let output = arguments.next().expect("Supply the output path.");
    let bytes = std::fs::read(input).expect("Cannot read the workspace.");
    let workspace: Workspace = serde_json::from_slice(&bytes).expect("Invalid workspace.");
    match prepare_module_artifact(&workspace.modules) {
        Ok(artifact) => std::fs::write(output, artifact).expect("Cannot write the output."),
        Err(diagnostic) => {
            eprintln!("{diagnostic:?}");
            std::process::exit(1);
        }
    }
}
