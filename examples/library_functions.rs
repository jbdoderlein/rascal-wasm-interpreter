//! Print the library functions that Rascal files can use, for the build variable
//! `RASCAL_LIBRARY`. The files must include all imported modules that are not in the runtime.
//! See experiments/compiler/README.md.
use rascal_wasm_interpreter::{ModuleSource, Session};

fn main() {
    let sources: Vec<_> = std::env::args()
        .skip(1)
        .map(|path| ModuleSource {
            code: std::fs::read_to_string(&path).expect("Read the module."),
            source: format!("file://{path}"),
        })
        .collect();
    let functions = Session::library_functions(&sources).expect("Parse the modules.");
    for function in functions {
        println!("{function}");
    }
}
