//! Measure a bounded source-module load with the production parser.
use rascal_wasm_interpreter::{ModuleSource, Session};
use std::{cell::Cell, env, fs, time::Instant};
fn main() {
    let path = env::args().nth(1).expect("Supply a Rascal module path.");
    let inputs: Vec<_> = env::args()
        .skip(1)
        .map(|source| ModuleSource {
            code: fs::read_to_string(&source).expect("The module file must be readable."),
            source,
        })
        .collect();
    let characters = inputs[0].code.chars().count();
    let mut session = Session::new();
    let polls = Cell::new(0);
    let start = Instant::now();
    let result = session.evaluate_workspace_with_interrupt(
        "test:///module-probe",
        "",
        &path,
        &inputs,
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 15_000_000
        },
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "source":path,"characters":characters,"polls":polls.get(),
            "elapsed_ms":start.elapsed().as_secs_f64()*1000.0,
            "diagnostic":result.result.diagnostic,"module":result.module
        }))
        .unwrap()
    );
}
