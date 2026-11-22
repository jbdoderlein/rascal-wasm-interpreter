use rascal_wasm_interpreter::{prepare_grammar_module, Session};

#[test]
fn parameter_templates_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/parameters-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/parameters-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let actual = session.evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        if let Some(error) = case["expectedError"].as_str() {
            let diagnostic = actual.diagnostic.expect(name);
            let expected = if error == "UndeclaredNonTerminal" {
                "UnsupportedGrammar"
            } else {
                error
            };
            assert_eq!(diagnostic.kind, expected, "{name}: {diagnostic:?}");
        } else {
            assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
            assert_eq!(
                actual.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}: {actual:?}"
            );
        }
    }
}

#[test]
fn native_grammar_helper_compiles_closed_parameter_uses() {
    let module = prepare_grammar_module(
        "test:///parameters.rsc",
        r#"module Parameters
        syntax Box[&T] = box: &T item;
        lexical Digits = [0-9]+;
        syntax Root = root: Box[Digits] number;
    "#,
    )
    .unwrap();
    let tree = module
        .parse("Root", "test:///parameters-input", "12")
        .unwrap();
    assert!(!tree.has_ambiguity());
    let root = &tree.node(tree.root()).alternatives()[0];
    assert_eq!(module.grammar().production(root.production).label, "root");
    assert!(module
        .parse("Root", "test:///parameters-rejected", "x")
        .is_err());
}

#[test]
fn retained_parameter_definitions_survive_module_reload() {
    use rascal_wasm_interpreter::ModuleSource;
    let mut session = Session::new();
    let mut sources = vec![
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main import Templates; lexical Digits=[0-9]+; syntax Root=Box[Digits];"
                .into(),
        },
        ModuleSource {
            source: "workspace:///Templates.rsc".into(),
            code: "module Templates syntax Box[&T]=box: &T item \"!\";".into(),
        },
    ];
    for code in ["import ParseTree;", "saved=#Root;"] {
        let actual = session
            .evaluate_workspace_with_interrupt(
                "test:///parameters-reload",
                code,
                &sources[0].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    sources[1].code = sources[1].code.replace('!', "?");
    for code in [
        "\"<parse(#Root,\"12?\")>\" == \"12?\";",
        "\"<parse(saved,\"12!\")>\" == \"12!\";",
    ] {
        let actual = session
            .evaluate_workspace_with_interrupt(
                "test:///parameters-reload",
                code,
                &sources[0].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
        assert_eq!(actual.value.as_deref(), Some("true"));
    }
}

#[test]
fn parameter_expansion_is_bounded_and_interruptible() {
    use std::cell::Cell;
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "lexical Digit=[0-9];",
        "syntax Grow[&T]=grow: Grow[Grow[&T]];",
        "syntax Root=Grow[Digit];",
    ] {
        let actual = session.evaluate("test:///parameters-limits", code);
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    let actual = session.evaluate("test:///parameters-limits", "parse(#Root,\"1\");");
    let error = actual.diagnostic.unwrap();
    assert_eq!(error.kind, "UnsupportedGrammar");
    assert!(error.message.contains("expansion limit"), "{error:?}");
    let polls = Cell::new(0);
    let actual = session.evaluate_with_interrupt(
        "test:///parameters-interrupt",
        "parse(#Root,\"1\");",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() >= 1000
        },
    );
    assert_eq!(actual.diagnostic.unwrap().kind, "Interrupted");
    let actual = session.evaluate("test:///parameters-recovery", "1+1;");
    assert_eq!(actual.value.as_deref(), Some("2"));
}

#[test]
fn parameterized_syntax_list_fields_are_indexed_as_ast_elements() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "lexical Digit=[0-9];",
        "syntax Many[&T]=many: {&T \",\"}+ items;",
        "syntax Root=Many[Digit];",
    ] {
        let actual = session.evaluate("test:///parameters-list", code);
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    let actual=session.evaluate("test:///parameters-list","{ Tree t=parse(#Root,\"1,2,3\").args[0]; \"<t.items[0]>\" == \"1\" && \"<t.items[1]>\" == \"2\" && \"<t.items[-1]>\" == \"3\"; }");
    assert!(actual.diagnostic.is_none(), "{actual:?}");
    assert_eq!(actual.value.as_deref(), Some("true"));
}
