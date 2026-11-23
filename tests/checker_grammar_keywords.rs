use rascal_wasm_interpreter::{prepare_grammar_module, ModuleSource, Session};

#[test]
fn keyword_alternatives_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/keywords-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/keywords-reference-results.json"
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

#[test]
fn native_helper_keeps_nonliteral_keyword_productions() {
    let grammar = prepare_grammar_module(
        "test:///keyword-alternatives.rsc",
        r#"module KeywordAlternatives
        syntax Basic = basic: "ztype";
        keyword Core = "if" | Basic;
        keyword Alias = Core | [x];
        lexical Identifier = [a-z]+ \ Alias;
    "#,
    )
    .unwrap();
    for input in ["ztype", "different", "xx"] {
        assert!(grammar
            .parse("Identifier", "test:///keyword-input", input)
            .is_ok());
    }
    for input in ["if", "x"] {
        assert!(grammar
            .parse("Identifier", "test:///keyword-rejected", input)
            .is_err());
    }
    assert!(grammar
        .parse("Core", "test:///keyword-direct", "ztype")
        .is_ok());
}

#[test]
fn retained_keyword_parser_keeps_its_definitions_after_redeclaration() {
    let mut session = Session::new();
    for code in [
        "import ParseTree;",
        "keyword K=\"if\";",
        "lexical Identifier=[a-z]+ \\ K;",
        "saved=parser(#Identifier);",
        "keyword K=\"else\";",
    ] {
        let result = session.evaluate("test:///keyword-retention", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    let result = session.evaluate("test:///keyword-retention", r#"{ Tree old=saved("else",|test:///old-keywords|); Tree current=parse(#Identifier,"allowed"); bool rejected=false; try {parse(#Identifier,"else");} catch: {rejected=true;} "<old>"=="else" && "<current>"=="allowed" && rejected; }"#);
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn unchanged_official_grammar_initializes_and_reifies_module() {
    use std::cell::Cell;
    let source = ModuleSource {
        source: "stdlib:///lang/rascal/syntax/Rascal.rsc".into(),
        code: include_str!("../stdlib/lang/rascal/syntax/Rascal.rsc").into(),
    };
    let mut session = Session::new();
    let polls = Cell::new(0);
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///official-initialization",
            "#Module == #Module;",
            &source.source,
            std::slice::from_ref(&source),
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > 10_000_000
            },
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}
