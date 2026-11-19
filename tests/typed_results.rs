use rascal_wasm_interpreter::Session;

#[test]
fn intermediate_types_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/typed-result-cases.json"
    ))
    .unwrap();
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/typed-result-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(observations) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true);
        if case["freshSession"] == true {
            session.reset();
        }
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let actual = session.evaluate(&source, code);
        if let Some(error) = expected["error"].as_str() {
            assert_ne!(error, "Throw", "These cases compare static errors.");
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(error) {
                failures.push(format!("{name}: expected {error}, got {actual:?}"));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {actual:?}",
                expected["actual"]
            ));
        }
        if let Some(diagnostic) = actual.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count()
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
