use rascal_wasm_interpreter::Session;

#[test]
fn subtype_matches_selected_jvm_types_and_rejects_unsupported_symbols() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/type-subtype/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/type-subtype/results.json")).unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true);
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{}", case["name"].as_str().unwrap());
        let result = session.evaluate(&source, case["command"].as_str().unwrap());
        if case["category"] == "reference-only" {
            // An unsupported case can become supported. It must then give the JVM value.
            let unsupported = result
                .diagnostic
                .as_ref()
                .is_some_and(|d| d.kind.starts_with("Unsupported"));
            let supported = result.diagnostic.is_none()
                && result.value.as_deref() == case["expected"].as_str();
            assert!(unsupported || supported, "{case}: {result:?}");
        } else if case.get("expectedError").is_some() {
            let error = result.diagnostic.unwrap();
            assert_eq!(error.kind, "CallFailed");
            assert_eq!(error.location.source, source);
            assert_eq!(error.location.offset, 0);
            assert_eq!(
                error.location.length,
                case["command"].as_str().unwrap().len() - 1
            );
        } else {
            assert!(result.diagnostic.is_none(), "{case}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap()
            );
        }
    }
}
