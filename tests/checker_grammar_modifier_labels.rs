use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn associativity_words_remain_unambiguous_production_labels() {
    let module = prepare_grammar_module(
        "test:///modifier-labels.rsc",
        r#"module ModifierLabels
        lexical Label = left: "l" | right: "r" | leftover: "x" | rightward: "y";
        lexical Left = atom: "n" > left left: Left lhs "+" Left rhs;
        lexical Right = atom: "n" > right right: Right lhs "^" Right rhs;
    "#,
    )
    .unwrap();
    for (input, label) in [
        ("l", "left"),
        ("r", "right"),
        ("x", "leftover"),
        ("y", "rightward"),
    ] {
        let tree = module.parse("Label", "test:///label-input", input).unwrap();
        assert!(!tree.has_ambiguity());
        let root = &tree.node(tree.root()).alternatives()[0];
        assert_eq!(module.grammar().production(root.production).label, label);
    }
    for (sort, input, label, nested_position) in
        [("Left", "n+n+n", "left", 0), ("Right", "n^n^n", "right", 2)]
    {
        let tree = module.parse(sort, "test:///modifier-input", input).unwrap();
        assert!(!tree.has_ambiguity());
        let root = &tree.node(tree.root()).alternatives()[0];
        assert_eq!(module.grammar().production(root.production).label, label);
        let nested = &tree.node(root.children[nested_position]).alternatives()[0];
        assert_eq!(module.grammar().production(nested.production).label, label);
    }
    let GrammarModuleError::Parse(error) = module
        .parse("Label", "test:///label-rejected", "z")
        .unwrap_err()
    else {
        panic!("Expected a parse error")
    };
    assert_eq!(error.location.source, "test:///label-rejected");
    assert_eq!(error.location.offset, 0);
    assert_eq!(error.location.length, 1);
}

#[test]
fn contextual_labels_and_fields_work_in_repl_grammars() {
    let mut session = Session::new();
    for command in [
        "import ParseTree;",
        "lexical Letter=letter: [a-z];",
        "syntax Pair=left: Letter left Letter right;",
        "Pair p=parse(#Pair,\"ab\");",
    ] {
        let result = session.evaluate("test:///contextual-labels", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
    }
    let result = session.evaluate(
        "test:///contextual-labels",
        "p is left && \"<p.left>\" == \"a\" && \"<p.right>\" == \"b\";",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn modifier_labels_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/modifier-labels-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/modifier-labels-reference-results.json"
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
