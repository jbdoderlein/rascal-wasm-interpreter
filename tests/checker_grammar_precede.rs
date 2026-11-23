use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn prefix_class_conditions_control_entry_without_consuming_input() {
    let module = prepare_grammar_module(
        "test:///precede.rsc",
        r#"module Precede
        lexical Positive = [ab] [a] << "x";
        lexical Negative = [ab] [a] !<< "x";
        lexical Complement = [ab] ![a] << "x";
        lexical NotComplement = [ab] ![a] !<< "x";
        lexical AtStart = [a] !<< "x";
        lexical PositiveAtStart = [a] << "x";
        lexical Combined = [ab] [a] << [b] !<< "x" !>> [z];
        lexical Unicode = [🦀] [🦀] << "x";
    "#,
    )
    .unwrap();
    for (sort, input) in [
        ("Positive", "ax"),
        ("Negative", "bx"),
        ("Complement", "bx"),
        ("NotComplement", "ax"),
        ("AtStart", "x"),
        ("Combined", "ax"),
        ("Unicode", "🦀x"),
    ] {
        let tree = module.parse(sort, "test:///precede-input", input).unwrap();
        assert!(!tree.has_ambiguity(), "{sort}");
        assert_eq!(
            tree.source().slice(tree.node(tree.root()).span),
            Some(input)
        );
    }
    for (sort, input, offset) in [
        ("Positive", "bx", 1),
        ("Negative", "ax", 1),
        ("Complement", "ax", 1),
        ("NotComplement", "bx", 1),
        ("PositiveAtStart", "x", 0),
        ("Combined", "bx", 1),
    ] {
        let GrammarModuleError::Parse(error) = module
            .parse(sort, "test:///precede-rejected", input)
            .unwrap_err()
        else {
            panic!("Expected a parse error for {sort}")
        };
        assert_eq!(error.location.source, "test:///precede-rejected");
        assert_eq!(error.location.offset, offset, "{sort}");
        assert_eq!(error.location.length, 1, "{sort}");
    }
}

#[test]
fn positive_precede_on_separated_syntax_list_preserves_fields() {
    let mut session = Session::new();
    for command in [
        "import ParseTree;",
        "layout Space=[\\ ]*;",
        "lexical Letter=[a-z];",
        "syntax Arguments=args: \"(\" [(\\ ] << {Letter \",\"}+ items \")\";",
    ] {
        let result = session.evaluate("test:///precede-list", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
    }
    let result = session.evaluate(
        "test:///precede-list",
        "{ Tree t=parse(#Arguments,\"(a,b)\"); Tree spaced=parse(#Arguments,\"( a, b)\"); \"<t.items>\" == \"a,b\" && \"<spaced.items>\" == \"a, b\" && \"<t.items[0]>\" == \"a\"; }",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn precede_conditions_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/precede-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/precede-reference-results.json"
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
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}"
        );
    }
}
