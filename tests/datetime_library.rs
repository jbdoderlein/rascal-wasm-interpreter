use rascal_wasm_interpreter::Session;

#[test]
fn datetime_library_matches_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/datetime-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/datetime-library/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        assert_eq!(case["command"], observation["command"]);
        let result = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        if let Some(kind) = case["nativeError"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, "stdlib:///DateTime.rsc");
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
