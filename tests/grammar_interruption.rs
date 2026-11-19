use std::cell::Cell;

use rascal_wasm_interpreter::{
    prepare_grammar_module, prepare_grammar_module_with_interrupt, GrammarModuleError, ParseError,
    ParseErrorKind, Source, Span,
};

const MODULE_SOURCE: &str = "test:///grammar/module";
const INPUT_SOURCE: &str = "test:///grammar/input";
const MODULE: &str =
    "module Test::Interrupt\nlexical Text = [a-z]+;\nsyntax Start = \"🦀\" \"\\n\" Text;";
const INPUT: &str = "🦀\nabcdefghijklmnopqrstuvwxyz";

fn budget(checkpoints: &Cell<usize>, limit: usize) -> impl Fn() -> bool + '_ {
    move || {
        checkpoints.set(checkpoints.get() + 1);
        checkpoints.get() >= limit
    }
}

fn parse_error(error: GrammarModuleError, source: &str, text: &str) -> ParseError {
    let GrammarModuleError::Parse(error) = error else {
        panic!("Expected a parser error, received {error:?}");
    };
    let location = &error.location;
    assert_eq!(location.source, source);
    assert_eq!(
        Some(location.clone()),
        Source::new(source, text).location(Span {
            start: location.offset,
            end: location.offset + location.length,
        })
    );
    error
}

fn interrupted(error: GrammarModuleError, source: &str, text: &str) -> ParseError {
    let error = parse_error(error, source, text);
    assert_eq!(error.kind, ParseErrorKind::Interrupted);
    assert!(error.expected.is_empty());
    assert_eq!(error.location.length, 0);
    error
}

#[test]
fn preparation_stops_at_the_first_source_checkpoint() {
    let checkpoints = Cell::new(0);
    let error =
        prepare_grammar_module_with_interrupt(MODULE_SOURCE, MODULE, &budget(&checkpoints, 1))
            .unwrap_err();
    let error = interrupted(error, MODULE_SOURCE, MODULE);
    assert_eq!(checkpoints.get(), 1);
    assert_eq!(error.location.offset, 0);
}

#[test]
fn preparation_stops_during_source_parsing_and_can_restart() {
    let checkpoints = Cell::new(0);
    let error =
        prepare_grammar_module_with_interrupt(MODULE_SOURCE, MODULE, &budget(&checkpoints, 80))
            .unwrap_err();
    interrupted(error, MODULE_SOURCE, MODULE);
    assert_eq!(checkpoints.get(), 80);
    let grammar = prepare_grammar_module_with_interrupt(MODULE_SOURCE, MODULE, &|| false).unwrap();
    assert_eq!(grammar.name(), "Test::Interrupt");
    assert!(grammar.parse("Start", INPUT_SOURCE, INPUT).is_ok());
}

#[test]
fn late_preparation_interruption_does_not_return_a_partial_module() {
    let text = "module Lowering\nlexical Text = [a-z]+;";
    let checkpoints = Cell::new(0);
    let grammar = prepare_grammar_module_with_interrupt(MODULE_SOURCE, text, &|| {
        checkpoints.set(checkpoints.get() + 1);
        false
    })
    .unwrap();
    let total = checkpoints.get();
    for limit in [total - 1, total] {
        checkpoints.set(0);
        let error = prepare_grammar_module_with_interrupt(
            MODULE_SOURCE,
            text,
            &budget(&checkpoints, limit),
        )
        .unwrap_err();
        interrupted(error, MODULE_SOURCE, text);
        assert_eq!(checkpoints.get(), limit);
    }
    assert!(grammar.parse("Text", INPUT_SOURCE, "abc").is_ok());
    assert!(prepare_grammar_module(MODULE_SOURCE, text).is_ok());
}

#[test]
fn prepared_grammar_stops_at_the_first_parse_checkpoint() {
    let grammar = prepare_grammar_module(MODULE_SOURCE, MODULE).unwrap();
    let checkpoints = Cell::new(0);
    let error = grammar
        .parse_with_interrupt("Start", INPUT_SOURCE, INPUT, &budget(&checkpoints, 1))
        .unwrap_err();
    let error = interrupted(error, INPUT_SOURCE, INPUT);
    assert_eq!(checkpoints.get(), 1);
    assert_eq!(error.location.offset, 0);
    assert!(grammar.parse("Start", INPUT_SOURCE, INPUT).is_ok());
}

#[test]
fn mid_parse_interruption_preserves_unicode_locations_and_grammar_reuse() {
    let grammar = prepare_grammar_module(MODULE_SOURCE, MODULE).unwrap();
    for limit in [8, 16, 24] {
        let checkpoints = Cell::new(0);
        let error = grammar
            .parse_with_interrupt("Start", INPUT_SOURCE, INPUT, &budget(&checkpoints, limit))
            .unwrap_err();
        let error = interrupted(error, INPUT_SOURCE, INPUT);
        assert_eq!(checkpoints.get(), limit);
        assert!(error.location.offset >= 2);
        assert_eq!(error.location.begin.line, 2);
        assert_eq!(error.location.begin.column, error.location.offset - 2);
        assert!(grammar.parse("Start", INPUT_SOURCE, INPUT).is_ok());
        let forest = grammar
            .parse_with_interrupt("Start", INPUT_SOURCE, INPUT, &|| false)
            .unwrap();
        assert_eq!(forest.node(forest.root()).span.end, INPUT.chars().count());
    }
}

#[test]
fn syntax_errors_remain_distinct_from_interruption() {
    let invalid_module = "module Broken\nsyntax Start = @;";
    let error = prepare_grammar_module_with_interrupt(MODULE_SOURCE, invalid_module, &|| false)
        .unwrap_err();
    assert_eq!(
        parse_error(error, MODULE_SOURCE, invalid_module).kind,
        ParseErrorKind::Syntax
    );
    interrupted(
        prepare_grammar_module_with_interrupt(MODULE_SOURCE, invalid_module, &|| true).unwrap_err(),
        MODULE_SOURCE,
        invalid_module,
    );
    let grammar = prepare_grammar_module(MODULE_SOURCE, MODULE).unwrap();
    let input = "🦀\n?";
    let error = grammar
        .parse_with_interrupt("Start", INPUT_SOURCE, input, &|| false)
        .unwrap_err();
    let error = parse_error(error, INPUT_SOURCE, input);
    assert_eq!(error.kind, ParseErrorKind::Syntax);
    assert_eq!((error.location.offset, error.location.length), (2, 1));
    interrupted(
        grammar
            .parse_with_interrupt("Start", INPUT_SOURCE, input, &|| true)
            .unwrap_err(),
        INPUT_SOURCE,
        input,
    );
}
