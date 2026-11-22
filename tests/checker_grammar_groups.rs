use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};

#[test]
fn associativity_groups_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/groups-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/groups-reference-results.json"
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
        if let Some(expected) = case["runtimeExpectedError"].as_str() {
            let diagnostic = result.diagnostic.as_ref().expect(name);
            assert_eq!(diagnostic.kind, expected, "{name}: {result:?}");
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
fn reader_normalizes_outer_groups_without_changing_leaf_labels() {
    let module = prepare_grammar_module(
        "test:///groups.rsc",
        r#"module Groups
        lexical Mixed = assoc (left (plus: Mixed "+" Mixed) | right (power: Mixed "^" Mixed)) | atom: "n";
        lexical Right = right (left (plus: Right "+" Right) | non-assoc (power: Right "^" Right)) | atom: "n";
        lexical Modified = left (right power: Modified "^" Modified) | atom: "n";
        lexical Flat = left (plus: Flat "+" Flat > power: Flat "^" Flat) | atom: "n";
        lexical Non = non-assoc (left (plus: Non "+" Non) | right (power: Non "^" Non)) | atom: "n";
        "#,
    ).unwrap();
    for (sort, input, expected, position) in [
        ("Mixed", "n^n^n", "power", 0),
        ("Mixed", "n+n^n", "plus", 0),
        ("Right", "n+n^n", "power", 2),
        ("Modified", "n^n^n", "power", 0),
        ("Flat", "n+n^n", "plus", 0),
    ] {
        let forest = module.parse(sort, "test:///groups-input", input).unwrap();
        assert!(!forest.has_ambiguity(), "{sort}: {input}");
        let root = &forest.node(forest.root()).alternatives()[0];
        let nested = &forest.node(root.children[position]).alternatives()[0];
        assert_eq!(
            module.grammar().production(nested.production).label,
            expected,
            "{sort}: {input}"
        );
    }
    let error = module
        .parse("Non", "test:///groups-rejected", "n+n^n")
        .unwrap_err();
    let GrammarModuleError::Parse(error) = error else {
        panic!("{error:?}")
    };
    assert_eq!(error.location.source, "test:///groups-rejected");
    assert!(error.location.offset <= 5);
}

#[test]
fn source_adt_named_tree_keeps_its_constructor_and_fields() {
    let mut session = Session::new();
    for code in ["data Tree = appl(int n);", "Tree t=appl(7);"] {
        let result = session.evaluate("test:///user-tree", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    let result = session.evaluate("test:///user-tree", "t is appl && t has n && t.n == 7;");
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn generic_tree_exposes_labels_and_retains_uptr_fields() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "lexical Expr=pair: Expr lhs \"+\" Expr rhs | leaf: \"n\";",
        "Tree t=parse(#Expr,\"n+n\");",
    ] {
        let result = session.evaluate("test:///generic-tree", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    // ResultFactory.visitAbstractData and ConcreteSyntaxResult define this view.
    let result = session.evaluate(
        "test:///generic-tree",
        "<t is pair,t is appl,t has lhs,t.lhs?,t has prod,t.prod?,t.lhs is leaf>;",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(
        result.value.as_deref(),
        Some("<true,false,true,true,true,true,true>")
    );
}

#[test]
fn production_modifiers_retain_grammar_tags() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "lexical Tagged = @category=\"operator\" left operator: Tagged \"+\" Tagged | atom: \"n\";",
    ] {
        let result = session.evaluate("test:///tagged-group", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    // Attributes.mods2attrs retains both tag and associativity attributes.
    let result = session.evaluate(
        "test:///tagged-group",
        r#"parse(#Tagged,"n+n").prod.attributes == {\assoc(\left()),\tag("category"("operator"))};"#,
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}
