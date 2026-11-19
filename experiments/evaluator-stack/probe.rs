use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    io::{self, Read},
    time::Instant,
};

fn run() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let request: Value = serde_json::from_str(&input).unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(request["modules"].clone()).unwrap();
    let active = request["active"].as_str().unwrap();
    let mut session = Session::new();
    for case in request["cases"].as_array().unwrap() {
        if case["freshSession"].as_bool().unwrap_or(false) {
            session.reset();
        }
        let source = case["source"].as_str().unwrap();
        let code = case["command"].as_str().unwrap();
        // Measure parsing and name resolution in a separate empty session.
        let parsing = Cell::new(0_u64);
        let cancel = case["cancel"].as_bool().unwrap_or(false);
        if cancel {
            let result = Session::new().evaluate_with_interrupt(source, code, &|| {
                parsing.set(parsing.get() + 1);
                false
            });
            assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredVariable");
        }
        let checks = Cell::new(0_u64);
        let start = Instant::now();
        let result = session
            .evaluate_workspace_with_interrupt(source, code, active, &modules, &|| {
                checks.set(checks.get() + 1);
                cancel && checks.get() >= parsing.get() + 100_000
            })
            .result;
        println!(
            "{}",
            json!({"name":case["name"], "result":result,
            "elapsedMs":start.elapsed().as_secs_f64()*1000.0,
            "checkpoints":checks.get(), "parseCheckpoints":parsing.get()})
        );
    }
}

fn main() {
    let stack_bytes: usize = std::env::args()
        .nth(1)
        .expect("Supply the thread stack size in bytes.")
        .parse()
        .unwrap();
    std::thread::Builder::new()
        .name("evaluator-stack-probe".into())
        .stack_size(stack_bytes)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}
