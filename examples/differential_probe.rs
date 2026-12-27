//! Run the commands of one module, and print each complete result as one line of JSON.
//! See experiments/compiler/differential/run.py.
use rascal_wasm_interpreter::{ModuleSource, Session};
use std::{cell::Cell, env, fs, path::Path};

fn main() {
    let path = env::args()
        .nth(1)
        .expect("Usage: differential_probe MODULE_FILE");
    let path = Path::new(&path);
    let text = fs::read_to_string(path).unwrap();
    let name = path.file_stem().unwrap().to_str().unwrap();
    let edited: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("// edit "))
        .collect();
    let mut modules = Vec::new();
    for entry in fs::read_dir(path.parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rsc") {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let mut code = fs::read_to_string(&path).unwrap();
        if edited.contains(&name) {
            // The compiled code applies only to the identical text.
            code.push_str("// edited\n");
        }
        modules.push(ModuleSource {
            source: format!("test:///{name}.rsc"),
            code,
        });
    }
    let import = format!("import {name};");
    let commands = text.lines().filter_map(|line| line.strip_prefix("// > "));
    let mut session = Session::new();
    for (step, code) in std::iter::once(&import[..]).chain(commands).enumerate() {
        let polls = Cell::new(0_u64);
        let result = session.evaluate_workspace_with_interrupt(
            &format!("test:///repl{step}"),
            code,
            &format!("test:///{name}.rsc"),
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > 20_000_000
            },
        );
        let record = serde_json::json!({"command": code, "result": result.result});
        println!("{record}");
    }
}
