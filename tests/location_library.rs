use rascal_wasm_interpreter::Session;

#[test]
fn location_module_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/location-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/location-library/reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    assert_eq!(cases.len(), reference.len());
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{observation}");
        let result = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}"
        );
    }

    let source = "test:///repl/mavenize";
    let code = "Location::mavenize(|file:///a.jar|);";
    let result = session.evaluate(source, code);
    let error = result.diagnostic.expect("Maven resolution is unavailable");
    assert_eq!(error.kind, "UnsupportedOperation");
    assert_eq!(error.location.source, "stdlib:///Location.rsc");
    let declaration = include_str!("../stdlib/Location.rsc")
        .chars()
        .skip(error.location.offset)
        .take(error.location.length)
        .collect::<String>();
    assert_eq!(declaration.trim(), "java loc mavenize(loc jar);");
}
