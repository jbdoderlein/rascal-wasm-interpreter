use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn gallery_prerequisites_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/spacetime-dsls/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    assert_eq!(cases.len(), reference.len());
    for (case, expected) in cases.iter().zip(reference) {
        assert_eq!(expected["passed"], true, "{expected}");
        assert_eq!(case["command"], expected["command"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, case["command"].as_str().unwrap());
        if let Some(kind) = case
            .get("expectedLanguageError")
            .unwrap_or(&case["expectedError"])
            .as_str()
        {
            let error = actual.diagnostic.as_ref().expect(name);
            assert_eq!(error.kind, kind, "{name}: {actual:?}");
            assert_eq!(error.location.source, source);
            assert!(error.location.length > 0);
        } else {
            assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
            assert_eq!(
                actual.value.as_deref().unwrap_or("void"),
                expected["actual"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn test_functions_load_without_automatic_execution() {
    let modules = [ModuleSource {
        source: "test:///Tests.rsc".into(),
        code: "module Tests\ntest bool good()=true;\ntest bool bad(){throw 7;}".into(),
    }];
    let mut session = Session::new();
    let result = session.evaluate_workspace_with_interrupt(
        "test:///call",
        "good();",
        &modules[0].source,
        &modules,
        &|| false,
    );
    assert!(result.result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.result.value.as_deref(), Some("true"));
}

#[test]
fn solve_interrupt_preserves_updates_and_restores_scope() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///setup", "int counter=0;")
        .diagnostic
        .is_none());
    let polls = Cell::new(0);
    let result =
        session.evaluate_with_interrupt("test:///solve", "solve(counter)counter+=1;", &|| {
            polls.set(polls.get() + 1);
            polls.get() > 100_000
        });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    let value = session.evaluate("test:///after", "counter;");
    assert!(value.diagnostic.is_none(), "{value:?}");
    assert!(value.value.unwrap().parse::<usize>().unwrap() > 0);
    assert_eq!(
        session
            .evaluate("test:///after", "counter=7;")
            .value
            .as_deref(),
        Some("7")
    );
}
