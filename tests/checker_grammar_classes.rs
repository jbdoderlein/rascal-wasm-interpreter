use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn complemented_classes_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/classes-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/classes-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        assert_eq!(case["command"], observation["command"]);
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
fn complemented_lookahead_preserves_input_and_error_locations() {
    let module = prepare_grammar_module(
        "test:///classes.rsc",
        r#"module Classes
        lexical Stop = "x" !>> ![a-c];
        lexical Go = "x" >> ![a-c];
        lexical StopInput = Stop [a-z]?;
        lexical GoInput = Go [a-z]?;
        lexical Text = ![`\<\>\\\n]+ !>> ![`\<\>\\\n];
        "#,
    )
    .unwrap();
    for (sort, input, accepted) in [
        ("StopInput", "x", true),
        ("StopInput", "xa", true),
        ("StopInput", "xz", false),
        ("GoInput", "x", false),
        ("GoInput", "xa", false),
        ("GoInput", "xz", true),
        ("Text", "abc😀", true),
        ("Text", "abc`", false),
    ] {
        match module.parse(sort, "test:///classes-input", input) {
            Ok(forest) => {
                assert!(accepted, "{sort}: {input:?}");
                assert!(!forest.has_ambiguity());
                assert_eq!(
                    forest.source().slice(forest.node(forest.root()).span),
                    Some(input)
                );
            }
            Err(GrammarModuleError::Parse(error)) => {
                assert!(!accepted, "{sort}: {input:?}: {error:?}");
                assert_eq!(error.location.source, "test:///classes-input");
                assert!(error.location.offset <= input.chars().count());
            }
            Err(error) => panic!("{error:?}"),
        }
    }
}

#[test]
fn incomplete_complemented_lookahead_is_rejected() {
    for operand in ["!", "! [", "! \"x\""] {
        let text = format!("module Classes\nlexical Item = \"x\" !>> {operand};");
        let error = prepare_grammar_module("test:///classes-invalid", &text).unwrap_err();
        let GrammarModuleError::Parse(error) = error else {
            panic!("{error:?}")
        };
        assert_eq!(error.location.source, "test:///classes-invalid");
        assert!(error.location.offset >= text.find("!>>").unwrap());
        assert!(error.location.offset <= text.len());
    }
}
