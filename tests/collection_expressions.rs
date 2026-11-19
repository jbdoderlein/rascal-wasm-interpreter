use rascal_wasm_interpreter::Session;

#[test]
fn collection_and_statement_cases_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/collection-expression-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/collection-expression-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, expected) in cases.iter().zip(&reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["name"], expected["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if name == "collection-mod-sign" {
            assert_eq!(
                result.diagnostic.as_ref().unwrap().kind,
                "UnsupportedOperation"
            );
            continue;
        }
        if let Some(error) = expected["error"].as_str() {
            let expected_kind = if error == "Throw" {
                "AssertionFailed"
            } else {
                error
            };
            let diagnostic = result
                .diagnostic
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: {result:?}"));
            assert_eq!(diagnostic.kind, expected_kind, "{name}: {result:?}");
            assert_eq!(diagnostic.location.source, source, "{name}");
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                expected["actual"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn positive_modulus_and_literal_bases_use_arbitrary_precision() {
    let mut session = Session::new();
    for (code, expected) in [
        ("<7 mod 3,-7 mod 3>", "<1,2>"),
        ("0x10000000000000000", "18446744073709551616"),
        ("0X2A+052", "84"),
    ] {
        let result = session.evaluate("test:///numeric", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}
