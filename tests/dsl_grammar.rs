use rascal_wasm_interpreter::{prepare_grammar_module, Condition, GrammarBuilder, Session, Symbol};

#[test]
fn grammar_prerequisites_match_pinned_jvm() {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/grammar-cases.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in cases.as_array().unwrap() {
        let command = case["command"].as_str().unwrap();
        let result = session.evaluate("test:///dsl-grammar", command);
        assert!(result.diagnostic.is_none(), "{}: {result:?}", case["name"]);
        let expected = case["expected"].as_str().unwrap();
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            expected,
            "{}: {command}",
            case["name"]
        );
    }
}

#[test]
fn source_preparation_retains_occurrence_specific_exclusions() {
    let module = prepare_grammar_module(
        "test:///grammar",
        r#"module M
        lexical Name = @category="Variable" name: ([a-zA-Z][a-zA-Z0-9]*);
        syntax Type = base: "i" | ref: "&" Type!ref!multi | multi: "[" Type!multi "]";
        syntax Selected = Type!ref Type;
        syntax Formals = {Type ","}* formals;
        syntax Args = {Type ","}+ args;
        "#,
    )
    .unwrap();
    for name in ["a", "Ab12"] {
        assert!(module.parse("Name", "test:///input", name).is_ok());
    }
    for name in ["", "1a", "a_"] {
        assert!(module.parse("Name", "test:///input", name).is_err());
    }
    for input in ["i", "&i", "[i]", "[&i]"] {
        assert!(
            module.parse("Type", "test:///input", input).is_ok(),
            "{input}"
        );
    }
    for input in ["&&i", "&[i]", "[[i]]"] {
        assert!(
            module.parse("Type", "test:///input", input).is_err(),
            "{input}"
        );
    }
    for input in ["", "i", "&i,[i]"] {
        assert!(
            module.parse("Formals", "test:///input", input).is_ok(),
            "{input}"
        );
    }
    for input in ["", "i,", ",i"] {
        assert!(
            module.parse("Args", "test:///input", input).is_err(),
            "{input}"
        );
    }
    assert!(module.parse("Args", "test:///input", "i,&i").is_ok());
    assert!(module.parse("Selected", "test:///input", "i&i").is_ok());
    assert!(module.parse("Selected", "test:///input", "&ii").is_err());
}

#[test]
fn builder_exclusions_match_head_and_label_without_text_filtering() {
    let mut b = GrammarBuilder::new();
    let choice = b.nonterminal("Choice");
    let unrelated = b.nonterminal("Unrelated");
    let selected = b.nonterminal("Selected");
    b.production(choice, "keep", vec![Symbol::literal("x")]);
    b.production(choice, "drop", vec![Symbol::literal("x")]);
    b.production(unrelated, "keep", vec![Symbol::literal("x")]);
    let root = b.production(selected, "", vec![choice.into(), unrelated.into()]);
    b.condition(root, 0, Condition::Except("drop".into()));
    b.condition(root, 0, Condition::Except("missing".into()));
    let grammar = b.build(selected).unwrap();
    let forest = grammar.parse("test:///input", "xx").unwrap();
    assert!(!forest.has_ambiguity());
}

#[test]
fn input_errors_retain_source_and_position() {
    let mut session = Session::new();
    for command in [
        "import ParseTree;",
        r#"lexical Name=([a-zA-Z][a-zA-Z0-9]*);"#,
    ] {
        assert!(session
            .evaluate("test:///declaration", command)
            .diagnostic
            .is_none());
    }
    let result = session.evaluate("test:///command", r#"parse(#Name,"a_",|test:///name|);"#);
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "ParseError");
    assert_eq!(error.location.source, "test:///name");
    assert_eq!(error.location.offset, 1);
    assert_eq!(error.location.begin.column, 1);
}

#[test]
fn owned_logo_grammar_parses_gallery_input() {
    use rascal_wasm_interpreter::ModuleSource;
    let sources = [
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main import spacetime::demo::logo::Logo; import ParseTree;".into(),
        },
        ModuleSource {
            source: "workspace:///spacetime/demo/logo/Logo.rsc".into(),
            code: include_str!("../libraries/spacetime/src/spacetime/demo/logo/Logo.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for command in [
        "import spacetime::demo::logo::Logo;",
        "import ParseTree;",
        r#"parse(#Logo,"forward n(1,2) turn 90");"#,
    ] {
        let result = session.evaluate_workspace_with_interrupt(
            "test:///logo",
            command,
            &sources[0].source,
            &sources,
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
    }
}
