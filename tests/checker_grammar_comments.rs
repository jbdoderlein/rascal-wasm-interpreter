use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError, Session};
use std::cell::Cell;

#[test]
fn grammar_block_comments_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/comments-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/comments-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        let command = case["command"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        assert_eq!(observation["command"], case["command"]);
        let actual = session.evaluate(&source, command);
        if let Some(kind) = case["runtimeExpectedError"].as_str() {
            let diagnostic = actual.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= command.chars().count()
            );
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
fn comments_are_layout_and_close_at_the_first_delimiter() {
    let module = prepare_grammar_module(
        "test:///comments.rsc",
        r#"
        /* before */ module /* header */ Comments
        lexical Item /* name */ = /* outer /* inner */ item: "x";
        lexical CommentText = "/*";
        lexical Stars = /*****/ "x"; /* after */
    "#,
    )
    .unwrap();
    for (sort, input) in [("Item", "x"), ("CommentText", "/*"), ("Stars", "x")] {
        let forest = module.parse(sort, "test:///comment-input", input).unwrap();
        assert!(!forest.has_ambiguity());
        assert_eq!(
            forest.source().slice(forest.node(forest.root()).span),
            Some(input)
        );
    }
    for text in [
        "module Bad lexical Item = /* unclosed",
        "module Bad lexical Item = /* outer /* inner */ extra */ \"x\";",
        "module Bad lexical Item = /*\0*/ \"x\";",
    ] {
        let GrammarModuleError::Parse(error) =
            prepare_grammar_module("test:///bad-comments", text).unwrap_err()
        else {
            panic!("Expected a syntax error")
        };
        assert_eq!(error.location.source, "test:///bad-comments");
        assert!(error.location.offset <= text.chars().count());
    }
}

#[test]
fn interrupting_comment_parsing_preserves_the_previous_grammar() {
    let mut session = Session::new();
    for command in ["import ParseTree;", "lexical Stable = \"x\";"] {
        let result = session.evaluate("test:///comment-setup", command);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    let command = format!("lexical New = /* {} */ \"y\";", "* text / 🦀 ".repeat(100));
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///interrupted-comment", &command, &|| {
        polls.set(polls.get() + 1);
        polls.get() >= 200
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    let result = session.evaluate("test:///comment-recovery", "\"<parse(#Stable,\"x\")>\";");
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("\"x\""));
    let result = session.evaluate("test:///comment-retry", "lexical New = /**/ \"y\";");
    assert!(result.diagnostic.is_none(), "{result:?}");
}
