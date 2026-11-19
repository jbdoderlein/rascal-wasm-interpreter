use std::cell::Cell;

use rascal_wasm_interpreter::{
    Evaluation, GrammarBuilder, Location, ParseErrorKind, Session, Source, Span, Symbol,
};

const SOURCE: &str = "test:///interruption";
const LOOP_BUDGET: usize = 10_000;

fn budget(checkpoints: &Cell<usize>, limit: usize) -> impl Fn() -> bool + '_ {
    move || {
        checkpoints.set(checkpoints.get() + 1);
        checkpoints.get() >= limit
    }
}

fn success(session: &mut Session, code: &str) -> Evaluation {
    let result = session.evaluate(SOURCE, code);
    assert!(result.diagnostic.is_none(), "{code:?}: {result:?}");
    result
}

fn value(session: &mut Session, code: &str, expected: &str) {
    assert_eq!(success(session, code).value.as_deref(), Some(expected));
}

fn error(session: &mut Session, code: &str, kind: &str) {
    let result = session.evaluate(SOURCE, code);
    assert_eq!(result.diagnostic.as_ref().unwrap().kind, kind, "{result:?}");
}

fn valid_location(location: &Location, source: &str, code: &str) {
    let input = Source::new(source, code);
    assert_eq!(location.source, source);
    assert!(location.offset + location.length <= input.len());
    assert_eq!(
        location,
        &input
            .location(Span {
                start: location.offset,
                end: location.offset + location.length,
            })
            .unwrap()
    );
}

fn interrupted_loop(session: &mut Session, code: &str) -> Evaluation {
    interrupted_loop_at(session, code, SOURCE, code)
}
fn interrupted_loop_at(
    session: &mut Session,
    code: &str,
    location_source: &str,
    location_code: &str,
) -> Evaluation {
    interrupted_loop_sources(session, code, &[(location_source, location_code)])
}
fn interrupted_loop_sources(
    session: &mut Session,
    code: &str,
    sources: &[(&str, &str)],
) -> Evaluation {
    // Each finite case requires a session binding or IO. A fresh session
    // stops at name resolution after parsing and before loop evaluation.
    let parse_checks = Cell::new(0);
    let missing = Session::new().evaluate_with_interrupt(SOURCE, code, &|| {
        parse_checks.set(parse_checks.get() + 1);
        false
    });
    assert_eq!(missing.diagnostic.unwrap().kind, "UndeclaredVariable");
    let limit = parse_checks.get() + LOOP_BUDGET;
    let checkpoints = Cell::new(0);
    let result = session.evaluate_with_interrupt(SOURCE, code, &budget(&checkpoints, limit));
    assert_eq!(result.value, None, "{result:?}");
    let diagnostic = result.diagnostic.as_ref().expect("The command must stop.");
    assert_eq!(diagnostic.kind, "Interrupted", "{result:?}");
    let (location_source, location_code) = sources
        .iter()
        .find(|(source, _)| *source == diagnostic.location.source)
        .expect("The location must identify the command or its called function.");
    valid_location(&diagnostic.location, location_source, location_code);
    assert!(checkpoints.get() >= limit);
    result
}

#[test]
fn parser_interruption_is_distinct_from_syntax_errors_and_retains_location() {
    let mut builder = GrammarBuilder::new();
    let start = builder.nonterminal("Text");
    builder.production(
        start,
        "text",
        vec![
            Symbol::literal("🦀"),
            Symbol::literal("\n"),
            Symbol::literal("ok"),
        ],
    );
    let grammar = builder.build(start).unwrap();
    let code = "🦀\nok";
    let checkpoints = Cell::new(0);
    let interrupted = grammar
        .parse_with_interrupt(SOURCE, code, &budget(&checkpoints, 3))
        .unwrap_err();
    assert_eq!(interrupted.kind, ParseErrorKind::Interrupted);
    valid_location(&interrupted.location, SOURCE, code);
    let syntax = grammar.parse(SOURCE, "🦀\n?").unwrap_err();
    assert_eq!(syntax.kind, ParseErrorKind::Syntax);
    assert_eq!((syntax.location.offset, syntax.location.length), (2, 1));
    assert!(grammar.parse(SOURCE, code).is_ok());
    assert!(grammar
        .parse_with_interrupt(SOURCE, code, &|| false)
        .is_ok());
}

#[test]
fn early_interruption_does_not_change_bindings_functions_or_imports() {
    let mut session = Session::new();
    value(&mut session, "int count=7;", "7");
    for code in [
        "count=99;",
        "int fresh=1;",
        "int freshFunction(int n)=n;",
        "import IO;",
    ] {
        let checkpoints = Cell::new(0);
        let result = session.evaluate_with_interrupt(SOURCE, code, &budget(&checkpoints, 1));
        assert_eq!(result.value, None);
        assert_eq!(result.output, "");
        let diagnostic = result.diagnostic.unwrap();
        assert_eq!(diagnostic.kind, "Interrupted");
        valid_location(&diagnostic.location, SOURCE, code);
    }
    value(&mut session, "count", "7");
    error(&mut session, "fresh", "UndeclaredVariable");
    error(&mut session, "freshFunction(1)", "UndeclaredVariable");
    error(&mut session, "println(1)", "UndeclaredVariable");
}

#[test]
fn loop_interruption_preserves_completed_global_changes_functions_and_io() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    success(&mut session, "import IO;");
    success(&mut session, "int next(int n)=n+1;");
    interrupted_loop(&mut session, "while(count<10000) { count+=1; }");
    value(&mut session, "count>0 && count<10000", "true");
    value(&mut session, "next(41)", "42");
    let count = success(&mut session, "count").value.unwrap();
    assert_eq!(
        success(&mut session, "println(count);").output,
        format!("{count}\n")
    );
    let next = (count.parse::<usize>().unwrap() + 1).to_string();
    value(&mut session, "count+=1;", &next);
}

#[test]
fn interrupted_blocks_remove_local_bindings_and_restore_shadowed_globals() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    value(&mut session, "int shadow=7;", "7");
    interrupted_loop(
        &mut session,
        "{ int shadow=99; int temporary=1; while(count<10000) { int inner=2; count+=1; } }",
    );
    value(&mut session, "count>0 && count<10000", "true");
    value(&mut session, "shadow", "7");
    error(&mut session, "temporary", "UndeclaredVariable");
    error(&mut session, "inner", "UndeclaredVariable");
    value(&mut session, "int temporary=3;", "3");
}

#[test]
fn interrupted_function_calls_restore_parameters_and_function_source() {
    let mut session = Session::new();
    value(&mut session, "int n=7;", "7");
    let definition = "int descend(int n)=n<=0 ? 0 : descend(n-1);";
    let defined = session.evaluate("test:///function", definition);
    assert!(defined.diagnostic.is_none(), "{defined:?}");

    // Count parsing checkpoints before an undeclared call. Then allow function execution.
    let code = "descend(40)";
    let parsing = Cell::new(0);
    let missing = Session::new().evaluate_with_interrupt(SOURCE, code, &|| {
        parsing.set(parsing.get() + 1);
        false
    });
    assert_eq!(missing.diagnostic.unwrap().kind, "UndeclaredVariable");
    let checkpoints = Cell::new(0);
    let result =
        session.evaluate_with_interrupt(SOURCE, code, &budget(&checkpoints, parsing.get() + 30));
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "Interrupted");
    valid_location(&diagnostic.location, "test:///function", definition);
    value(&mut session, "n", "7");
    value(&mut session, "descend(4)", "0");
    let next = session.evaluate(SOURCE, "1/0").diagnostic.unwrap();
    assert_eq!(next.kind, "ArithmeticException");
    valid_location(&next.location, SOURCE, "1/0");
}

#[test]
fn interruption_retains_output_before_the_loop_and_does_not_repeat_it() {
    let mut session = Session::new();
    success(&mut session, "import IO;");
    value(&mut session, "int count=0;", "0");
    let result = interrupted_loop(
        &mut session,
        "{ println(\"before\"); while(count<10000) { count+=1; } println(\"after\"); }",
    );
    assert_eq!(result.output, "before\n");
    value(&mut session, "count>0 && count<10000", "true");
    let next = success(&mut session, "println(\"next\");");
    assert_eq!(next.output, "next\n");
}

#[test]
fn repeated_interruption_does_not_disable_later_commands() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    for _ in 0..3 {
        value(&mut session, "count=0;", "0");
        interrupted_loop(&mut session, "while(count<10000) { count+=1; }");
        value(&mut session, "count>0 && count<10000", "true");
        let next = session.evaluate_with_interrupt(SOURCE, "6*7", &|| false);
        assert!(next.diagnostic.is_none(), "{next:?}");
        assert_eq!(next.value.as_deref(), Some("42"));
    }
}

#[test]
fn reset_after_interruption_discards_globals_functions_and_imports() {
    let mut session = Session::new();
    success(&mut session, "import IO;");
    success(&mut session, "int identity(int n)=n;");
    value(&mut session, "int count=0;", "0");
    interrupted_loop(&mut session, "while(count<10000) { count+=1; }");
    session.reset();
    error(&mut session, "count", "UndeclaredVariable");
    error(&mut session, "identity(1)", "UndeclaredVariable");
    error(&mut session, "println(1)", "UndeclaredVariable");
    value(&mut session, "int count=5;", "5");
}

#[test]
fn string_templates_and_generator_results_restore_context_after_interrupts() {
    for code in [
        "\"<while(count<10000) { count+=1;>x<}>\"",
        "[tick() | x <- [1..10000]]",
        "(0 | it+tick() | x <- [1..10000])",
    ] {
        let mut session = Session::new();
        value(&mut session, "int count=0;", "0");
        let definition = "int tick() {count+=1;return count;}";
        let source = "test:///tick-definition";
        assert!(session.evaluate(source, definition).diagnostic.is_none());
        interrupted_loop_sources(&mut session, code, &[(SOURCE, code), (source, definition)]);
        value(&mut session, "count>0 && count<10000", "true");
        error(&mut session, "x", "UndeclaredVariable");
        value(&mut session, "[x+1 | x <- [1,2]]", "[2,3]");
    }
}

#[test]
fn definedness_and_defaults_do_not_catch_interrupts() {
    for code in ["spin()?", "spin() ? 99"] {
        let mut session = Session::new();
        value(&mut session, "int count=0;", "0");
        let definition = "int spin() {while(count<10000) count+=1; return count;}";
        let source = "test:///spin-definition";
        assert!(session.evaluate(source, definition).diagnostic.is_none());
        interrupted_loop_at(&mut session, code, source, definition);
        value(&mut session, "count>0 && count<10000", "true");
        value(&mut session, "missing ? 7", "7");
        let count = success(&mut session, "count").value.unwrap();
        value(&mut session, "count ?= 0;", &count);
    }
}

#[test]
fn interrupted_tuple_field_updates_preserve_labels_values_and_session_context() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    value(&mut session, "int shadow=7;", "7");
    value(
        &mut session,
        "tuple[int n,str text] pair=<0,\"kept\">;",
        "<0,\"kept\">",
    );
    success(&mut session, "prior=pair;");
    success(&mut session, "import IO;");
    success(
        &mut session,
        "int next(tuple[int total,str note] p)=p.total+1;",
    );

    // The global count permits the existing helper to measure parser checkpoints.
    interrupted_loop(
        &mut session,
        "{ int shadow=99; int temporary=1; while(count<10000) { pair=pair[n=pair.n+1]; count=pair.n; } }",
    );
    value(&mut session, "count>0 && count<10000", "true");
    value(&mut session, "pair.n>0 && pair.n<10000", "true");
    // Interruption can occur between the tuple assignment and the count assignment.
    value(&mut session, "pair.n==count || pair.n==count+1", "true");
    value(&mut session, "pair.text", "\"kept\"");
    value(&mut session, "prior", "<0,\"kept\">");
    value(&mut session, "shadow", "7");
    error(&mut session, "temporary", "UndeclaredVariable");
    value(&mut session, "next(pair)==pair.n+1", "true");

    let before = success(&mut session, "pair.n").value.unwrap();
    assert_eq!(
        success(&mut session, "println(pair.n);").output,
        format!("{before}\n")
    );
    success(&mut session, "pair.n+=1;");
    let after = (before.parse::<usize>().unwrap() + 1).to_string();
    value(&mut session, "pair.n", &after);
    value(&mut session, "pair has n && pair has text", "true");
    value(&mut session, "prior==<0,\"kept\">", "true");
}
