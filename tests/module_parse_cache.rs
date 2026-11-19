use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session};
use std::collections::BTreeMap;

const URI: &str = "test:///Cached.rsc";

fn input(code: &str) -> [ModuleSource; 1] {
    [ModuleSource {
        source: URI.into(),
        code: code.into(),
    }]
}

fn prepare(session: &Session, modules: &[ModuleSource]) {
    let result = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "",
        URI,
        modules,
        &BTreeMap::from([(URI.into(), "Cached".into())]),
        &|| false,
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert!(result.missing_modules.is_empty(), "{result:?}");
}

fn value(result: Evaluation, expected: &str) {
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some(expected));
}

#[test]
fn prepared_modules_reload_transactionally_and_cancel_without_losing_state() {
    let mut session = Session::new();
    value(session.evaluate("test:///repl", "int retained = 7;"), "7");
    let original = input("module Cached int answer() = 42;");
    prepare(&session, &original);
    prepare(&session, &original);
    let loaded = session.evaluate_workspace_with_interrupt(
        "test:///run",
        "answer();",
        URI,
        &original,
        &|| false,
    );
    assert!(loaded.module.unwrap().reloaded);
    value(loaded.result, "42");

    let replacement = input("module Cached int answer() = 43;");
    prepare(&session, &replacement);
    let cancelled = session.evaluate_workspace_with_interrupt(
        "test:///run",
        "retained = 0;",
        URI,
        &replacement,
        &|| true,
    );
    assert!(cancelled.module.is_none());
    assert_eq!(cancelled.result.diagnostic.unwrap().kind, "Interrupted");
    value(
        session.evaluate("test:///repl", "answer() + retained;"),
        "49",
    );

    let loaded = session.evaluate_workspace_with_interrupt(
        "test:///run",
        "answer();",
        URI,
        &replacement,
        &|| false,
    );
    assert!(loaded.module.unwrap().reloaded);
    value(loaded.result, "43");
    let invalid = input("module Cached\n // é😀\n int answer() = @;");
    let failed = session.evaluate_workspace_with_interrupt(
        "test:///run",
        "retained = 0;",
        URI,
        &invalid,
        &|| false,
    );
    let diagnostic = failed.result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "UnsupportedSyntax");
    assert_eq!(diagnostic.location.source, URI);
    assert_eq!(diagnostic.location.begin.line, 3);
    assert_eq!(
        diagnostic.location.offset,
        invalid[0].code[..invalid[0].code.find('@').unwrap()]
            .chars()
            .count()
    );
    value(
        session.evaluate("test:///repl", "answer() + retained;"),
        "50",
    );
    prepare(&session, &original);
    value(
        session
            .evaluate_workspace_with_interrupt("test:///run", "answer();", URI, &original, &|| {
                false
            })
            .result,
        "42",
    );
}

#[test]
fn prepared_grammar_sources_remain_runtime_data_after_replacement_and_reset() {
    let mut session = Session::new();
    for literal in ["a", "b", "a"] {
        let modules = input(&format!(
            "module Cached import ParseTree; syntax Letter = \"{literal}\"; bool check() = \"<parse(#Letter,\"{literal}\")>\" == \"{literal}\";"
        ));
        prepare(&session, &modules);
        prepare(&session, &modules);
        value(
            session
                .evaluate_workspace_with_interrupt(
                    "test:///run",
                    "check();",
                    URI,
                    &modules,
                    &|| false,
                )
                .result,
            "true",
        );
    }
    session.reset();
    assert_eq!(
        session
            .evaluate("test:///run", "check();")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
    let modules = input("module Cached import ParseTree; syntax Letter = \"a\"; bool check() = \"<parse(#Letter,\"a\")>\" == \"a\";");
    prepare(&session, &modules);
    value(
        session
            .evaluate_workspace_with_interrupt("test:///run", "check();", URI, &modules, &|| false)
            .result,
        "true",
    );
}
