use rascal_wasm_interpreter::{prepare_grammar_module, Session};

#[test]
fn string_precede_conditions_match_pinned_jvm_cases() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/string-precede-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/official-module-trees/string-precede-reference-results.json"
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
fn native_helper_supports_string_conditions_on_literals_and_empty_subjects() {
    let module = prepare_grammar_module(
        "test:///string-precede.rsc",
        r#"module StringPrecede
        lexical Positive = "ab" "ab" << "x";
        lexical Negative = "ba" "ab" !<< "x";
        lexical Empty = "ab" "ab" << ();
        lexical Unicode = "😀a" "😀a" << "x";
        lexical Tag = "\\" !<< "{" [a-z]* "\\" !<< "}";
    "#,
    )
    .unwrap();
    for (sort, input) in [
        ("Positive", "abx"),
        ("Negative", "bax"),
        ("Empty", "ab"),
        ("Unicode", "😀ax"),
        ("Tag", "{abc}"),
    ] {
        let forest = module
            .parse(sort, "test:///string-precede-input", input)
            .unwrap();
        assert!(!forest.has_ambiguity());
        assert_eq!(
            forest.source().slice(forest.node(forest.root()).span),
            Some(input)
        );
    }
    assert!(module
        .parse("Tag", "test:///string-precede-rejected", "{abc\\}")
        .is_err());
}

#[test]
fn unchanged_official_grammar_passes_source_preparation() {
    use rascal_wasm_interpreter::ModuleSource;
    use std::{cell::Cell, collections::BTreeMap};
    let input = ModuleSource {
        source: "stdlib:///lang/rascal/syntax/Rascal.rsc".into(),
        code: include_str!("../stdlib/lang/rascal/syntax/Rascal.rsc").into(),
    };
    let session = Session::new();
    let polls = Cell::new(0);
    let result = session.prepare_workspace_with_interrupt(
        "test:///official-source",
        "",
        &input.source,
        std::slice::from_ref(&input),
        &BTreeMap::new(),
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 10_000_000
        },
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert!(result.missing_modules.is_empty(), "{result:?}");
}
