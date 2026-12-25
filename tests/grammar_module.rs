use rascal_wasm_interpreter::{prepare_grammar_module, GrammarModuleError};

const EXPRESSION: &str = include_str!("../examples/Example/Expressions.rsc");

#[test]
fn expression_declarations_prepare_and_parse_new_text() {
    let module = prepare_grammar_module("test:///expressions.rsc", EXPRESSION).unwrap();
    assert_eq!(module.name(), "Example::Expressions");
    for input in ["1+2*3", "1 + 2 * 3", "(1+2)*3", "1+2+3"] {
        let forest = module.parse("Expr", "test:///input", input).unwrap();
        assert_eq!(
            forest.source().slice(forest.node(forest.root()).span),
            Some(input)
        );
        assert!(
            !forest.has_ambiguity(),
            "Unexpected ambiguity for {input:?}"
        );
    }
    assert!(module.parse("Expr", "test:///bad", "1+?").is_err());
}

#[test]
fn source_ambiguity_remains_visible_in_the_target_forest() {
    let module = prepare_grammar_module(
        "test:///amb.rsc",
        r#"module Amb
        syntax Expr = pair: Expr "+" Expr | atom: "n";
    "#,
    )
    .unwrap();
    let forest = module.parse("Expr", "test:///amb", "n+n+n").unwrap();
    assert_eq!(forest.node(forest.root()).alternatives().len(), 2);
    assert!(forest.has_ambiguity());
}

#[test]
fn keyword_exclusion_and_lexical_repetition_work_from_source() {
    let module = prepare_grammar_module(
        "test:///names.rsc",
        r#"module Names
        lexical Name = [a-z]+ !>> [a-z] \ "if";
    "#,
    )
    .unwrap();
    assert!(module.parse("Name", "test:///keyword", "if").is_err());
    for input in ["a", "iffy", "name"] {
        assert!(module.parse("Name", "test:///name", input).is_ok());
    }
}

#[test]
fn repetitions_preserve_internal_layout_without_consuming_trailing_layout() {
    let module = prepare_grammar_module(
        "test:///repeat.rsc",
        r#"module Repeat
        layout WS = [\ ]*;
        syntax Many = "a"*;
        syntax Some = "a"+;
        syntax Optional = "a"?;
    "#,
    )
    .unwrap();
    for start in ["Many", "Some"] {
        for input in ["a", "aa", "a a"] {
            assert!(module.parse(start, "test:///repeat", input).is_ok());
        }
        assert!(module.parse(start, "test:///trailing", "a ").is_err());
    }
    assert!(module.parse("Many", "test:///empty", "").is_ok());
    assert!(module.parse("Some", "test:///empty", "").is_err());
    assert!(module.parse("Optional", "test:///empty", "").is_ok());
    assert!(module.parse("Optional", "test:///two", "aa").is_err());
}

#[test]
fn nullable_recursive_source_grammar_retains_cycles() {
    let module = prepare_grammar_module(
        "test:///cycle.rsc",
        r#"module Cycle
        syntax A = binary: A A | empty: | atom: "a";
    "#,
    )
    .unwrap();
    for input in ["", "a"] {
        let forest = module.parse("A", "test:///cycle", input).unwrap();
        assert!(forest.has_cycles());
    }
}

#[test]
fn source_errors_keep_the_source_identity() {
    match prepare_grammar_module("test:///undefined.rsc", "module Bad syntax A = Missing;")
        .unwrap_err()
    {
        GrammarModuleError::Definition { location, message } => {
            assert_eq!(location.source, "test:///undefined.rsc");
            assert!(message.contains("Missing"));
        }
        error => panic!("Unexpected error: {error:?}"),
    }
    assert!(matches!(
        prepare_grammar_module("test:///bad.rsc", "module Bad syntax A ="),
        Err(GrammarModuleError::Parse(_))
    ));
}

#[test]
fn unsupported_source_constructs_are_rejected() {
    {
        let input = "module Bad import Other; syntax A = \"a\";";
        assert!(prepare_grammar_module("test:///unsupported.rsc", input).is_err());
    }
}

#[test]
fn adjacent_alternatives_include_an_empty_production() {
    let module = prepare_grammar_module(
        "test:///alternatives",
        r#"module M lexical A = "a"; lexical B = "b"; lexical X = A || B;
            lexical U = ("x" [a] || [b]);"#,
    )
    .unwrap();
    for input in ["a", "", "b"] {
        assert!(
            module.parse("X", "test:///input", input).is_ok(),
            "{input:?}"
        );
    }
    for input in ["xa", "xb"] {
        assert!(
            module.parse("U", "test:///input", input).is_ok(),
            "{input:?}"
        );
    }
    let ambiguous = prepare_grammar_module("test:///union", "module M lexical X = [a] || [b];");
    assert!(matches!(
        ambiguous,
        Err(GrammarModuleError::AmbiguousSource(_))
    ));
}

#[test]
fn case_insensitive_literals_filter_grammar_symbols() {
    let module = prepare_grammar_module(
        "test:///conditions",
        r#"module M
            lexical F = ":" >> 'éa' [éÉ] [aA];
            lexical NF = ":" !>> 'if' [a-zA-Z]+;
            lexical P = [a-zA-Z]+ 'if' << ":";
            lexical NP = [a-zA-Z]+ 'if' !<< ":";
            keyword KW = 'if';
            lexical Del = [a-zA-Z]+ \ KW;"#,
    )
    .unwrap();
    for (sort, accepted, rejected) in [
        ("F", ":éA", ":Éa"),
        ("NF", ":ig", ":iF"),
        ("P", "IF:", "ir:"),
        ("NP", "ir:", "IF:"),
        ("Del", "Ix", "iF"),
    ] {
        assert!(
            module.parse(sort, "test:///input", accepted).is_ok(),
            "{sort} accepted {accepted}"
        );
        assert!(
            module.parse(sort, "test:///input", rejected).is_err(),
            "{sort} rejected {rejected}"
        );
    }
}

#[test]
fn unicode_literals_escapes_and_ranges_prepare_from_source() {
    let module = prepare_grammar_module(
        "test:///unicode.rsc",
        r#"module Unicode
        lexical Crab = "\U01f980";
        lexical Greek = [α-ω]+;
    "#,
    )
    .unwrap();
    assert!(module.parse("Crab", "test:///crab", "🦀").is_ok());
    assert!(module.parse("Greek", "test:///greek", "αβω").is_ok());
    assert!(matches!(
        module.parse("Missing", "test:///missing", ""),
        Err(GrammarModuleError::UnknownNonterminal(_))
    ));
    assert!(prepare_grammar_module("test:///escape", r#"module Bad lexical A = "\q";"#).is_err());
    assert!(prepare_grammar_module("test:///range", "module Bad lexical A = [z-a];").is_err());
}

#[test]
fn module_names_can_contain_source_layout_and_comments() {
    let module = prepare_grammar_module(
        "test:///qualified",
        "module A // comment\n :: B syntax X = \"x\";",
    )
    .unwrap();
    assert_eq!(module.name(), "A::B");
}

#[test]
fn explicit_layout_occurrences_do_not_gain_duplicate_implicit_layout() {
    let module = prepare_grammar_module(
        "test:///layout",
        r#"module Layout
        layout WS = [\ ]*;
        syntax A = WS "a" WS;
    "#,
    )
    .unwrap();
    let forest = module.parse("A", "test:///layout", " a ").unwrap();
    assert!(!forest.has_ambiguity());
}

#[test]
fn start_declarations_and_repeated_nonterminal_definitions_prepare() {
    let module = prepare_grammar_module(
        "test:///start",
        r#"module Start
        start syntax Root = "a";
        syntax Root = "b";
        lexical Empty = ;
    "#,
    )
    .unwrap();
    assert!(module.parse("Root", "test:///start", "a").is_ok());
    assert!(module.parse("Root", "test:///start", "b").is_ok());
    assert!(module.parse("Empty", "test:///epsilon", "").is_ok());
}

#[test]
fn source_associativity_controls_the_result_and_rejects_nonassoc_chains() {
    let module = prepare_grammar_module("test:///assoc", r#"module Assoc
        syntax Power = atom: "n" > right power: Power "^" Power;
        syntax Compare = atom: "n" | group: "(" Compare ")" > non-assoc compare: Compare "==" Compare;
    "#).unwrap();
    let forest = module.parse("Power", "test:///power", "n^n^n").unwrap();
    assert!(!forest.has_ambiguity());
    let children = &forest.node(forest.root()).alternatives()[0].children;
    let right = &forest.node(*children.last().unwrap()).alternatives()[0];
    assert_eq!(module.grammar().production(right.production).label, "power");
    assert!(module
        .parse("Compare", "test:///compare", "n==n==n")
        .is_err());
    assert!(module
        .parse("Compare", "test:///compare", "(n==n)==n")
        .is_ok());
}

#[test]
fn unsupported_escapes_and_unescaped_special_characters_are_not_reinterpreted() {
    for input in [
        r#"module Bad lexical A = "<x>";"#,
        r#"module Bad lexical A = "\-";"#,
        r#"module Bad lexical A = [a-];"#,
        r#"module Bad lexical A = [<];"#,
    ] {
        assert!(matches!(
            prepare_grammar_module("test:///escape", input),
            Err(GrammarModuleError::Definition { .. })
        ));
    }
    let module = prepare_grammar_module(
        "test:///escaped",
        r#"module Escaped
        lexical A = "\<x\>";
        lexical Dash = [\-];
    "#,
    )
    .unwrap();
    assert!(module.parse("A", "test:///literal", "<x>").is_ok());
    assert!(module.parse("Dash", "test:///dash", "-").is_ok());
}

#[test]
fn follow_tokens_are_not_split_into_priority_operators() {
    let module = prepare_grammar_module(
        "test:///lookahead",
        r#"module Lookahead
        syntax Pair = "x" >> [a] "a";
    "#,
    )
    .unwrap();
    assert!(module.parse("Pair", "test:///lookahead", "xa").is_ok());
    assert!(prepare_grammar_module("test:///union", "module Bad lexical A = [a] || [b];").is_err());
}
