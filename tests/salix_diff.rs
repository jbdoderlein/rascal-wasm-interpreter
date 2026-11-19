use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;
#[test]
fn unchanged_salix_diff_produces_reference_patches() {
    let suite: serde_json::Value =
        serde_json::from_str(include_str!("../experiments/salix-diff/source-checks.json")).unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    let mut session = Session::new();
    let mut failures = Vec::new();
    for case in suite["cases"].as_array().unwrap() {
        let polls = Cell::new(0usize);
        let result = session.evaluate_workspace_with_interrupt(
            "test:///diff",
            case["code"].as_str().unwrap(),
            suite["active"].as_str().unwrap(),
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > 30_000_000
            },
        );
        assert!(
            result.module.is_some(),
            "Module load failed: {:?}",
            result.result
        );
        if result.result.diagnostic.is_some() || result.result.value.as_deref() != Some("true") {
            failures.push(format!("{}: {:?}", case["name"], result.result));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn selected_diff_dependencies_match_reference_values_and_errors() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/salix-diff/library-cases.json")).unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if let Some(kind) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            let d = result.diagnostic.expect(name);
            assert_eq!(d.kind, kind, "{name}: {d:?}");
            assert_eq!(d.location.source, source);
            assert!(d.location.offset + d.location.length <= code.chars().count());
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn carrier_interruption_keeps_the_input_and_session() {
    let mut session = Session::new();
    for code in [
        "import ListRelation;",
        "list[tuple[int,int]] rows=[<i,-i>|i<-[0..10000]];",
    ] {
        assert!(session
            .evaluate("test:///carrier-interrupt", code)
            .diagnostic
            .is_none());
    }
    let polls = Cell::new(0usize);
    let result =
        session.evaluate_with_interrupt("test:///carrier-interrupt", "carrier(rows);", &|| {
            polls.set(polls.get() + 1);
            polls.get() > 5000
        });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///carrier-interrupt", "rows[9999]==<9999,-9999>;")
            .value
            .as_deref(),
        Some("true")
    );
}
