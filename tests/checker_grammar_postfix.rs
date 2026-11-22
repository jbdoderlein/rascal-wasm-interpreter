use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn postfix_conditions_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/postfix-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/postfix-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        if case["freshSession"] == true {
            session = Session::new();
        }
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let actual = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        if let Some(kind) = case["runtimeExpectedError"].as_str() {
            let diagnostic = actual.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, "test:///postfix-rejected");
            assert!(diagnostic.location.offset + diagnostic.location.length <= 2);
        } else {
            assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
            assert_eq!(
                actual.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn reader_combines_exclusions_and_lookahead_without_duplicate_parses() {
    let module = prepare_grammar_module(
        "test:///postfix.rsc",
        r#"module Postfix
        lexical Term = selector: "s" | keep: "k";
        lexical Before = Term!selector item !>> "x";
        lexical Middle = Term item!selector !>> "x";
        lexical After = Term item !>> "x" !selector;
        lexical Plain = Term !>> "x" !selector;
        lexical Class = Term item !>> [x] !selector;
        lexical Repeated = Term item!selector!selector !>> "x" !selector;
    "#,
    )
    .unwrap();
    for sort in ["Before", "Middle", "After", "Plain", "Class", "Repeated"] {
        let forest = module.parse(sort, "test:///postfix-input", "k").unwrap();
        assert!(!forest.has_ambiguity(), "{sort}");
        let GrammarModuleError::Parse(error) = module
            .parse(sort, "test:///postfix-rejected", "s")
            .unwrap_err()
        else {
            panic!("Expected a parse error")
        };
        assert_eq!(error.location.source, "test:///postfix-rejected");
        assert!(error.location.offset <= 1);
    }
}
