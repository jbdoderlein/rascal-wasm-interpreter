use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn collection_composition_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-ql/composition/cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-ql/composition/results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [ModuleSource {
        source: "test:///Description.rsc".into(),
        code: include_str!("../experiments/spacetime-ql/composition/modules/Description.rsc")
            .into(),
    }];
    let mut session = Session::new();
    for (case, reference) in cases.iter().zip(&reference) {
        assert_eq!(case["command"], reference["command"]);
        assert_eq!(reference["passed"], true, "{reference}");
        let source = format!("test:///{}", case["name"].as_str().unwrap());
        if case["freshSession"] == true {
            session.reset();
        }
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(expected) = case["expectedError"].as_str() {
            let diagnostic = result.diagnostic.expect("The operation must fail.");
            assert_eq!(diagnostic.kind, expected, "{case}");
            assert_eq!(diagnostic.location.source, source);
        } else {
            assert!(result.diagnostic.is_none(), "{case}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{case}"
            );
        }
    }
}

#[test]
fn function_choice_retries_only_an_alternative_that_did_not_match() {
    let mut session = Session::new();
    let source = "test:///composition-choice";
    for code in [
        "import Exception;",
        "int identity(int n) = n;",
        "int zero(0) = 0;",
        "int keep(int n) = n + 10;",
        "int nested(int n) = zero(n);",
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    for (code, expected) in [
        ("(keep + (zero o identity))(1);", "11"),
        ("((zero o identity) + keep)(0);", "0"),
        ("((keep o identity) + (zero o identity))(2);", "12"),
    ] {
        let result = session.evaluate(source, code);
        assert_eq!(
            result.value.as_deref(),
            Some(expected),
            "{code}: {result:?}"
        );
    }
    let result = session.evaluate(source, "(keep + (nested o identity))(1);");
    assert_eq!(result.diagnostic.unwrap().kind, "CallFailed");
}
