//! Compare tree constructors with the pinned JVM fixtures.
use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn tree_construction_matches_reference_cases() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/tree-construction/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/tree-construction/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = vec![ModuleSource {
        source: "workspace:///Shell.rsc".into(),
        code: "module Shell".into(),
    }];
    let mut session = Session::new();
    for (case, observation) in cases.into_iter().zip(reference) {
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{observation}");
        let name = case["name"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(expected) = case["nativeError"].as_str() {
            let diagnostic = result
                .diagnostic
                .unwrap_or_else(|| panic!("{name}: missing diagnostic"));
            assert_eq!(diagnostic.kind, expected, "{name}");
            assert_eq!(diagnostic.location.source, format!("test:///repl/{name}"));
            let code = case["command"].as_str().unwrap();
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.unwrap_or_else(|| "void".into()),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}
