//! Execute individual user exercise cases through the public session API.

#[path = "../experiments/language-exercise/support.rs"]
mod support;

use serde::Serialize;
use std::{collections::BTreeMap, env, fs, path::Path};

#[derive(Serialize)]
struct Report {
    source_sha256: String,
    adaptation: &'static str,
    counts: BTreeMap<String, usize>,
    full_module: rascal_wasm_interpreter::WorkspaceEvaluation,
    tests: Vec<support::Observation>,
}
fn main() {
    let directory = env::args()
        .nth(1)
        .unwrap_or_else(|| "experiments/language-exercise".into());
    let directory = Path::new(&directory);
    let inventory: support::Inventory =
        serde_json::from_str(&fs::read_to_string(directory.join("inventory.json")).unwrap())
            .unwrap();
    let cases: Vec<support::Case> =
        serde_json::from_str(&fs::read_to_string(directory.join("cases.json")).unwrap()).unwrap();
    let source = fs::read_to_string(directory.join(&inventory.source)).unwrap();
    let tests = support::run(&inventory, &cases, &source);
    let mut counts = BTreeMap::new();
    for test in &tests {
        *counts.entry(test.status.clone()).or_default() += 1;
    }
    let full_module = support::run_module(&inventory, &source);
    let report = Report {
        source_sha256: inventory.sha256,
        adaptation: "Fresh session per isolated test. Remove only the test modifier. Load explicit dependencies.",
        counts,
        full_module,
        tests,
    };
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
