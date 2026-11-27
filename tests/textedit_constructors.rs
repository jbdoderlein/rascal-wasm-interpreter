use rascal_wasm_interpreter::Session;

#[test]
fn original_textedits_constructor_overloads_match_the_pinned_jvm() {
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/textedit-constructors/reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in observations {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["passed"], true, "{name}");
        let result = session.evaluate(
            &format!("test:///textedit-constructors/{name}"),
            case["command"].as_str().unwrap(),
        );
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["actual"],
            "{name}"
        );
    }
}
