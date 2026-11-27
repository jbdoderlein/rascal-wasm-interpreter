use rascal_wasm_interpreter::Session;

#[test]
fn subtracting_one_set_element_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/set-element-subtraction/reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["passed"], true, "{case}");
        let result = session.evaluate(
            &format!("test:///set-element-subtraction/{name}"),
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
