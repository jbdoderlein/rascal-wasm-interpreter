use rascal_wasm_interpreter::Session;
#[test]
fn pinned_real_number_cases() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/real-numbers/cases.json")).unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let result = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        if let Some(kind) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            assert_eq!(
                result.diagnostic.as_ref().map(|d| d.kind.as_str()),
                Some(kind),
                "{name}: {result:?}"
            );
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

#[test]
fn decimal_limits_do_not_discard_context() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///limits", "int kept=3;")
        .diagnostic
        .is_none());
    let result = session.evaluate("test:///limits", "1e100001+1.0;");
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    assert_eq!(
        session.evaluate("test:///limits", "kept;").value.as_deref(),
        Some("3")
    );
    assert_eq!(
        session
            .evaluate("test:///limits", "1e100001>1.0;")
            .value
            .as_deref(),
        Some("true")
    );
}

#[test]
fn interruption_keeps_completed_real_updates() {
    use std::cell::Cell;
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///real-interrupt", "real total=0.0;")
        .diagnostic
        .is_none());
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///real-interrupt",
        "while(true){total+=0.1;}",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 20_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    let result = session.evaluate("test:///real-interrupt", "total>0.0;");
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}
