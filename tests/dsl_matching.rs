use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn value_matching_matches_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/matching-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/matching-reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    let modules = [
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main".into(),
        },
        ModuleSource {
            source: "workspace:///MatchingGrammar.rsc".into(),
            code: include_str!(
                "../experiments/spacetime-dsls/matching-modules/MatchingGrammar.rsc"
            )
            .into(),
        },
    ];
    assert_eq!(cases.len(), reference.len());
    for (case, reference) in cases.iter().zip(reference) {
        assert_eq!(case["command"], reference["command"], "{}", case["name"]);
        assert_eq!(reference["passed"], true, "{}", case["name"]);
        let command = case["command"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///value-match",
                command,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{}: {result:?}", case["name"]);
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{}: {command}",
            case["name"]
        );
    }
}
