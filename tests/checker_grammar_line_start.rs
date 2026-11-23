use rascal_wasm_interpreter::{prepare_grammar_module, Session};

#[test]
fn line_start_conditions_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/line-start-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/line-start-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.into_iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let result = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        if let Some(kind) = case["runtimeExpectedError"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, format!("test:///repl/{name}"));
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
fn native_helper_anchors_the_subject_without_consuming_newlines() {
    let module = prepare_grammar_module(
        "test:///line-start.rsc",
        r#"module Lines
        lexical Line = ^ "x";
        lexical Pair = "😀\r\n" Line;
        lexical FalseStart = "a" Line;
        lexical Empty = ^ ();
        lexical Carriage = "\r" Empty;
        lexical Newline = "\n" Empty;
    "#,
    )
    .unwrap();
    for (sort, input) in [
        ("Line", "x"),
        ("Pair", "😀\r\nx"),
        ("Empty", ""),
        ("Newline", "\n"),
    ] {
        let forest = module
            .parse(sort, "test:///line-start-input", input)
            .unwrap();
        assert!(!forest.has_ambiguity());
        assert_eq!(
            forest.source().slice(forest.node(forest.root()).span),
            Some(input)
        );
    }
    for (sort, input) in [("FalseStart", "ax"), ("Carriage", "\r")] {
        assert!(module
            .parse(sort, "test:///line-start-rejected", input)
            .is_err());
    }
}
