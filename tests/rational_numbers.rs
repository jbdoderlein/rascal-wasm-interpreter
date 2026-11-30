use rascal_wasm_interpreter::Session;

#[test]
fn pinned_rational_number_cases() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/rational/cases.json")).unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let command = case["command"].as_str().unwrap();
        let result = session.evaluate(&format!("test:///repl/{name}"), command);
        match case["expectedError"].as_str() {
            Some("ParseError") => {
                let diagnostic = result.diagnostic.unwrap();
                assert_eq!(diagnostic.kind, "UnsupportedSyntax", "{name}");
                assert_eq!(diagnostic.location.offset, 2, "{name}");
                assert_eq!(diagnostic.location.length, 1, "{name}");
            }
            Some(kind) => {
                let diagnostic = result.diagnostic.unwrap();
                assert_eq!(diagnostic.kind, kind, "{name}");
                assert_eq!(diagnostic.message, "Illegal fraction 0/0", "{name}");
            }
            None => {
                assert!(result.diagnostic.is_none(), "{name}: {result:?}");
                assert_eq!(result.value.as_deref(), case["expected"].as_str(), "{name}");
            }
        }
    }
}

#[test]
fn rational_value_io() {
    let mut session = Session::new();
    for (command, expected) in [
        ("import ValueIO;", None),
        (
            r#"readTextValueString(#tuple[rat,rat,rat], "\<0r42,1r-2,2r0\>");"#,
            Some("<0r,-1r2,1r0>"),
        ),
        (
            "writeBinaryValueFile(|memory:///rationals.rv|, <123456789012345678901r4, -2r0, 0r>);",
            None,
        ),
        (
            "readBinaryValueFile(#tuple[rat,rat,rat], |memory:///rationals.rv|);",
            Some("<123456789012345678901r4,-1r0,0r>"),
        ),
    ] {
        let result = session.evaluate("test:///rational-value-io", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(result.value.as_deref(), expected, "{command}");
    }
}

#[test]
fn rational_literal_patterns() {
    let mut session = Session::new();
    for command in ["1r2 := 2r4;", "-1r2 := -2r4;"] {
        let result = session.evaluate("test:///rational-patterns", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{command}");
    }
    for (command, kind) in [
        ("1r2 := 0.5;", "UnexpectedType"),
        ("1r0 := 2r0;", "ArithmeticException"),
    ] {
        let result = session.evaluate("test:///rational-patterns", command);
        assert_eq!(result.diagnostic.unwrap().kind, kind, "{command}");
    }
}

#[test]
fn rational_promotion_and_zero_denominator() {
    let mut session = Session::new();
    for (command, expected) in [
        ("1r3 == 0.3;", "true"),
        ("1r3 + 0.0;", "0.3333333333"),
        ("num n = 1;", "1"),
        ("n / 1r3;", "3.000000000"),
        ("-1r2 / 0r;", "-1r0"),
        ("1r2 / -1r0;", "0r"),
        ("1r0 / -2r;", "1r0"),
        ("1r0 in {2r0};", "true"),
    ] {
        let result = session.evaluate("test:///rational-promotion", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{command}");
    }
    for (command, kind, message) in [
        ("1r2 / 0;", "ArithmeticException", "/ by zero"),
        ("0r / 0r;", "ArithmeticException", "Illegal fraction 0/0"),
        ("1r0 > -1r0;", "ArithmeticException", "Illegal fraction 0/0"),
        ("1r0 + 0.0;", "ArithmeticException", "Division by zero"),
        ("1r2 != 0;", "UnsupportedOperation", "rat and int"),
        ("1r2 / n;", "UnsupportedOperation", "rat and num"),
    ] {
        let result = session.evaluate("test:///rational-promotion", command);
        let diagnostic = result.diagnostic.unwrap();
        assert_eq!(diagnostic.kind, kind, "{command}");
        assert!(
            diagnostic.message.contains(message),
            "{command}: {diagnostic:?}"
        );
    }
}
