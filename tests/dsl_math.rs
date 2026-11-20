use rascal_wasm_interpreter::Session;

#[test]
fn pinned_jvm_dsl_math_displays_and_caught_errors() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/math-cases.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let result = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}: {result:?}"
        );
    }
}

#[test]
fn math_error_has_command_location_and_preserves_context() {
    let mut session = Session::new();
    for code in ["import util::Math;", "int kept=7;"] {
        assert!(session.evaluate("test:///setup", code).diagnostic.is_none());
    }
    let result = session.evaluate("test:///negative-sqrt", "sqrt(-1);");
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "ArithmeticException");
    assert!(diagnostic.message.contains("x < 0"), "{diagnostic:?}");
    assert_eq!(diagnostic.location.source, "test:///negative-sqrt");
    assert_eq!(
        session.evaluate("test:///after", "kept;").value.as_deref(),
        Some("7")
    );
}
