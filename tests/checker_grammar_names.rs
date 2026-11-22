use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn grammar_names_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/names-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/names-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        let code = case["command"].as_str().unwrap();
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        assert_eq!(case["command"], observation["command"]);
        let result = session.evaluate(&format!("test:///repl/{name}"), code);
        if let Some(error) = case["expectedError"].as_str() {
            let diagnostic = result.diagnostic.as_ref().expect(name);
            let expected = match error {
                "Throw" => "ParseError",
                "ParseError" => "UnsupportedSyntax",
                _ => error,
            };
            assert_eq!(diagnostic.kind, expected, "{name}: {result:?}");
            if error == "Throw" {
                assert_eq!(diagnostic.location.source, "test:///names-rejected-input");
                assert_eq!(diagnostic.location.offset, 0);
            } else {
                // The readers can reject a declaration at different points.
                assert_eq!(diagnostic.location.source, format!("test:///repl/{name}"));
                assert!(diagnostic.location.offset <= code.len());
            }
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}: {result:?}"
            );
        }
    }
}

#[test]
fn grammar_reader_normalizes_labels_and_preserves_exclusions() {
    let module = prepare_grammar_module(
        "test:///names.rsc",
        r#"module Names
        lexical Number = \real: [0-9]+;
        syntax Choice = \default: "d" | \real: "r" | keep: "k";
        syntax Selected = Choice!real!default;
        syntax Dashed = \non-assoc: "x";
        "#,
    )
    .unwrap();
    for (sort, input, label) in [
        ("Number", "12", "real"),
        ("Choice", "d", "default"),
        ("Dashed", "x", "non-assoc"),
    ] {
        let forest = module.parse(sort, "test:///names-input", input).unwrap();
        assert!(!forest.has_ambiguity());
        let root = forest.node(forest.root());
        let production = module
            .grammar()
            .production(root.alternatives()[0].production);
        assert_eq!(production.label, label);
    }
    assert!(module.parse("Selected", "test:///names-input", "k").is_ok());
    for input in ["r", "d"] {
        let error = module
            .parse("Selected", "test:///names-input", input)
            .unwrap_err();
        let GrammarModuleError::Parse(error) = error else {
            panic!("{error:?}")
        };
        assert_eq!(error.location.source, "test:///names-input");
        assert_eq!(error.location.offset, 0);
    }
}

#[test]
fn malformed_escaped_labels_fail_at_the_source() {
    for label in ["\\", "\\1name", "\\\\real", "\\ real"] {
        let text = format!("module Names\nsyntax Item = {label}: \"x\";");
        let error = prepare_grammar_module("test:///names-invalid", &text).unwrap_err();
        let GrammarModuleError::Parse(error) = error else {
            panic!("{error:?}")
        };
        assert_eq!(error.location.source, "test:///names-invalid");
        assert!(error.location.offset >= text.find('\\').unwrap());
        assert!(error.location.offset <= text.len());
    }
}
