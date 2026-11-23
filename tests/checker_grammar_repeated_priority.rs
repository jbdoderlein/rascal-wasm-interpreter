use rascal_wasm_interpreter::{prepare_grammar_module, Session};

#[test]
fn priorities_with_repeated_symbols_match_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/repeated-priority-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/repeated-priority-reference-results.json"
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
        if let Some(error) = case["runtimeExpectedError"].as_str() {
            assert_eq!(result.diagnostic.unwrap().kind, error, "{name}");
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn regular_helpers_preserve_ambiguity_instead_of_applying_deep_priority() {
    let grammar = prepare_grammar_module(
        "test:///repeated-priority.rsc",
        r#"module Priorities
        lexical E = many: {E ","}+ "!" > left add: E "+" E | atom: "n";
    "#,
    )
    .unwrap();
    assert!(grammar
        .parse("E", "test:///repeated-ambiguity", "n+n!")
        .unwrap()
        .has_ambiguity());
}
