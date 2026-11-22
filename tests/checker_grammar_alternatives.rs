use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn grouped_alternatives_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/alternatives-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/alternatives-reference-results.json"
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
        if case["expectedError"] == "ParseError" {
            let diagnostic = result.diagnostic.as_ref().expect(name);
            assert_eq!(diagnostic.kind, "UnsupportedSyntax", "{name}: {result:?}");
            assert_eq!(diagnostic.location.source, format!("test:///repl/{name}"));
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
fn reader_lowers_grouped_alternatives_without_duplicate_paths() {
    let module = prepare_grammar_module(
        "test:///alternatives.rsc",
        r#"module Alternatives
        lexical Digits = (("0" [0-9]) | "10");
        lexical Duplicate = (("a" | "b") | "a" | "b");
        lexical ClassAlt = ([ba] | [a-b]);
        lexical SeqAlt = ((("a" "b") "c") | ("a" "b" "c"));
        lexical RepeatedDuplicate = (("a" | "b")+ | ("b" | "a")+);
        lexical OptionalAlt = (() | "x");
        layout WS = [\ ]*;
        syntax Box = (("0" [0-9]) | "10") choice;
        "#,
    )
    .unwrap();
    for (sort, input) in [
        ("Digits", "09"),
        ("Digits", "10"),
        ("Duplicate", "a"),
        ("Duplicate", "b"),
        ("ClassAlt", "a"),
        ("SeqAlt", "abc"),
        ("RepeatedDuplicate", "aba"),
        ("OptionalAlt", ""),
        ("OptionalAlt", "x"),
        ("Box", "0 9"),
    ] {
        let forest = module
            .parse(sort, "test:///alternatives-input", input)
            .unwrap();
        assert!(!forest.has_ambiguity(), "{sort}: {input:?}");
        assert_eq!(
            forest.source().slice(forest.node(forest.root()).span),
            Some(input)
        );
    }
    for input in ["0", "11"] {
        let error = module
            .parse("Digits", "test:///alternatives-invalid", input)
            .unwrap_err();
        let GrammarModuleError::Parse(error) = error else {
            panic!("{error:?}")
        };
        assert_eq!(error.location.source, "test:///alternatives-invalid");
        assert!(error.location.offset <= input.len());
    }
}
