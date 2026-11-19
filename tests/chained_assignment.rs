use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn chained_assignments_match_pinned_values_errors_and_ranges() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/chained-assignment/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/chained-assignment/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, expected) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(expected["name"], name);
        assert_eq!(expected["passed"], true, "{name}: {expected}");
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let actual = session.evaluate(&source, code);
        if let Some(kind) = case["expectedLanguageError"].as_str() {
            let error = actual.diagnostic.as_ref().expect(name);
            assert_eq!(error.kind, kind, "{name}: {actual:?}");
            assert_eq!(error.location.source, source);
            assert!(error.location.offset + error.location.length <= code.chars().count());
            if let Some(location) = case
                .get("expectedLanguageRange")
                .unwrap_or(&expected["sourceLocation"])
                .as_object()
            {
                assert_eq!(
                    error.location.offset,
                    location["offset"].as_u64().unwrap() as usize,
                    "{name}: {error:?}"
                );
                assert_eq!(
                    error.location.length,
                    location["length"].as_u64().unwrap() as usize,
                    "{name}: {error:?}"
                );
            }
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
fn module_chain_retains_the_inner_value_and_updates_the_field() {
    let source = "test:///Chain.rsc";
    let modules = [ModuleSource {
        source: source.into(),
        code: "module Chain\nimport List;\ndata State=state(set[int] changedModules);\nState compute(list[int] mids){State ms=state({});set[int] topModuleIds;ms.changedModules=topModuleIds=toSet(mids);assert topModuleIds=={1,2};return ms;}".into(),
    }];
    let mut session = Session::new();
    let result = session.evaluate_workspace_with_interrupt(
        "test:///chain-module-call",
        "compute([2,1,2]).changedModules=={1,2};",
        source,
        &modules,
        &|| false,
    );
    assert!(result.result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.result.value.as_deref(), Some("true"));
}

#[test]
fn interrupting_the_rhs_preserves_the_outer_targets_and_session() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///setup", "int a=1;")
        .diagnostic
        .is_none());
    assert!(session
        .evaluate("test:///setup", "int b=2;")
        .diagnostic
        .is_none());
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///interrupted-chain",
        "a=b={while(true){int n=1;}}",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 100_000
        },
    );
    assert_eq!(
        result.diagnostic.as_ref().map(|e| e.kind.as_str()),
        Some("Interrupted"),
        "{result:?}"
    );
    assert_eq!(
        session.evaluate("test:///state", "<a,b>;").value.as_deref(),
        Some("<1,2>")
    );
    assert_eq!(
        session.evaluate("test:///retry", "a=b=3;").value.as_deref(),
        Some("3")
    );
}
