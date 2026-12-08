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

#[test]
fn math_functions_keep_the_pinned_vallang_rounding_and_scale() {
    let mut session = Session::new();
    let result = session.evaluate("test:///math", "import util::Math;");
    assert!(result.diagnostic.is_none(), "{result:?}");
    for (code, expected) in [
        ("toInt(-3r2);", "-1"),
        ("toReal(1r3);", "0.3333333333"),
        ("ceil(10000000001r10000000000);", "2"),
        ("floor(-10000000001r10000000000);", "-2"),
        ("round(-2.5);", "-3"),
        ("precision(1.235,3);", "1.24"),
        ("precision(-1.235,3);", "-1.24"),
        ("precision(999,2);", "1.0E+3"),
        ("numerator(1r0);", "1"),
        ("denominator(1r0);", "0"),
        ("E();", "2.7182818285"),
        ("exp(0);", "1."),
        ("exp(0.5);", "1.6487212708"),
        ("exp(1);", "2.7182818286"),
        ("exp(2);", "7.3890561000"),
        ("exp(-5.6);", "0.003697863715"),
        ("exp(8);", "2980.9579880000"),
        ("exp(60);", "114200739300000000000000000.0000000000"),
        ("ln(0.5);", "-0.6931471806"),
        ("ln(0.01);", "-4.6051701860"),
        ("ln(1);", "0E-10"),
        ("ln(2);", "0.6931471806"),
        ("ln(10);", "2.3025850930"),
        ("ln(3000);", "8.0063675676"),
        ("ln(2e+9);", "21.4164130176"),
        ("log(81,9);", "2.00000000000"),
        ("log2(4);", "2."),
        ("log10(100);", "2.00000000000"),
        ("log(0.01,2);", "-6.64385618978"),
        ("nroot(10,1);", "10.0000000000"),
        ("nroot(10,2);", "3.1622776602"),
        ("nroot(10,3);", "2.1544346900"),
        ("nroot(0,4);", "0E-10"),
        ("nroot(10000000,3);", "215.4434690032"),
        ("pow(7,2.0);", "48.9999999990"),
        ("pow(7,2.1);", "59.5258881570"),
        ("pow(4,0.5);", "2.0000000000"),
        ("pow(16,-0.5);", "0.2500000000"),
        ("pow(2,2e0);", "4."),
        (
            "pow(2,2e2);",
            "1606938040400000000000000000000000000000000000000000000000000.0000000000",
        ),
        ("tan(0);", "0."),
        ("tan(PI()/4);", "1.0000000000"),
        ("tan(-PI()/4);", "-1.0000000000"),
    ] {
        let result = session.evaluate("test:///math", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
}

#[test]
fn math_functions_preserve_reference_exception_payloads() {
    let mut session = Session::new();
    for code in ["import util::Math;", "import Exception;"] {
        let result = session.evaluate("test:///math", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    for (expression, pattern) in [
        ("exp(1r0)", r#"ArithmeticException("Division by zero")"#),
        ("nroot(1,0)", r#"ArithmeticException("/ by zero")"#),
        ("pow(0,-1)", r#"ArithmeticException("/ by zero")"#),
        ("log(2,1)", r#"ArithmeticException("Division by zero")"#),
        ("toInt(1r0)", r#"Java("ArithmeticException", "/ by zero")"#),
        (
            "arbInt(0)",
            r#"Java("IllegalArgumentException", "bound must be positive")"#,
        ),
        (
            "precision(4,-1)",
            r#"Java("IllegalArgumentException", "Digits \< 0")"#,
        ),
    ] {
        let code = format!(
            "(bool(){{try {{{expression};}} catch {pattern}: return true; return false;}})();"
        );
        let result = session.evaluate("test:///math", &code);
        assert_eq!(result.value.as_deref(), Some("true"), "{code}: {result:?}");
    }
}
