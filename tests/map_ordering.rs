use rascal_wasm_interpreter::Session;

#[test]
fn map_ordering_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/map-ordering/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/map-ordering/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, reference) in cases.iter().zip(reference) {
        assert_eq!(reference["command"], case["command"]);
        assert_eq!(reference["passed"], true);
        let result = session.evaluate("test:///map-ordering", case["command"].as_str().unwrap());
        assert!(result.diagnostic.is_none(), "{case}: {result:?}");
        assert_eq!(result.value.as_deref(), case["expected"].as_str(), "{case}");
    }
}
