//! Time identical scalar-check wrappers from the pinned upstream benchmark suite.
use rascal_wasm_interpreter::{ModuleSource, Session};
use serde::Deserialize;
use std::{
    env, fs,
    io::{self, Write},
    time::Instant,
};
#[derive(Deserialize)]
struct Manifest {
    modules: Vec<ModuleSource>,
    cases: Vec<Case>,
    warmups: usize,
    samples: usize,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    active: String,
    command: String,
    batch: usize,
    category: String,
    expected: String,
}
fn main() {
    let manifest: Manifest = serde_json::from_str(
        &fs::read_to_string(env::args().nth(1).expect("Supply a manifest.")).unwrap(),
    )
    .unwrap();
    for case in manifest.cases {
        if env::args().nth(2).is_some_and(|name| name != case.name) {
            continue;
        }
        let mut session = Session::new();
        let start = Instant::now();
        let load = session
            .evaluate_workspace_with_interrupt(
                "benchmark:///setup",
                "true;",
                &case.active,
                &manifest.modules,
                &|| false,
            )
            .result;
        let load_ms = start.elapsed().as_secs_f64() * 1000.;
        let mut diagnostic = load.diagnostic;
        let mut actual = None;
        let mut samples = Vec::new();
        let coverage = case.category == "coverage-only";
        if diagnostic.is_none() {
            for i in 0..(1 + if coverage {
                0
            } else {
                manifest.warmups + manifest.samples
            }) {
                let start = Instant::now();
                let result = session
                    .evaluate_workspace_with_interrupt(
                        "benchmark:///run",
                        &case.command,
                        &case.active,
                        &manifest.modules,
                        &|| false,
                    )
                    .result;
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                actual = result.value;
                diagnostic = result.diagnostic;
                if diagnostic.is_some() || actual.as_deref() != Some(&case.expected) {
                    break;
                }
                if i > manifest.warmups {
                    samples.push(elapsed);
                }
            }
        }
        let status = if diagnostic.is_some() {
            "diagnostic"
        } else if actual.as_deref() != Some(&case.expected) {
            "wrong-result"
        } else {
            "ok"
        };
        println!(
            "{}",
            serde_json::json!({"name":case.name,"status":status,"category":case.category,"batch":case.batch,"setupMs":load_ms,"actual":actual,"diagnostic":diagnostic,"samplesMs":samples})
        );
        io::stdout().flush().unwrap();
    }
}
