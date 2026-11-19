use rascal_wasm_interpreter::Session;

#[test]
fn basic_language_matches_pinned_jvm_values_errors_and_locations() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/basic-language-cases.json"
    ))
    .unwrap();
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/basic-language-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    for (case, reference) in cases.iter().zip(&observations) {
        if case["freshSession"] == true {
            session.reset();
        }
        assert_eq!(case["name"], reference["name"]);
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, case["command"].as_str().unwrap());
        if let Some(error) = reference["error"].as_str() {
            let kind = if error == "Throw" {
                reference["exceptionValue"]
                    .as_str()
                    .unwrap()
                    .split('(')
                    .next()
                    .unwrap()
            } else {
                error
            };
            let diagnostic = actual
                .diagnostic
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: expected {kind}, got {actual:?}"));
            assert_eq!(diagnostic.kind, kind, "{name}");
            if let Some(location) = reference["sourceLocation"].as_object() {
                assert_eq!(diagnostic.location.source, source, "{name}");
                assert_eq!(
                    diagnostic.location.offset,
                    location["offset"].as_u64().unwrap() as usize,
                    "{name}: {diagnostic:?}"
                );
                assert_eq!(
                    diagnostic.location.length,
                    location["length"].as_u64().unwrap() as usize,
                    "{name}: {diagnostic:?}"
                );
                assert_eq!(
                    diagnostic.location.begin.line,
                    location["beginLine"].as_u64().unwrap() as usize,
                    "{name}"
                );
                assert_eq!(
                    diagnostic.location.begin.column,
                    location["beginColumn"].as_u64().unwrap() as usize,
                    "{name}"
                );
                assert_eq!(
                    diagnostic.location.end.line,
                    location["endLine"].as_u64().unwrap() as usize,
                    "{name}"
                );
                assert_eq!(
                    diagnostic.location.end.column,
                    location["endColumn"].as_u64().unwrap() as usize,
                    "{name}"
                );
            }
        } else {
            assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
            let expected = reference["actual"].as_str().unwrap();
            assert_eq!(
                actual.value.as_deref().unwrap_or("void"),
                expected,
                "{name}"
            );
        }
    }
}
