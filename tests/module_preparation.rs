use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn discovery_reports_missing_siblings_and_shared_dependencies_without_initializing() {
    let mut session = Session::new();
    let sources=[
        ModuleSource{source:"test:///Main.rsc".into(),code:"module Main import IO; import Left; import Right; public int initialized=setup(); int setup(){println(1);return 1;}".into()},
        ModuleSource{source:"test:///Left.rsc".into(),code:"module Left import Shared; import MissingLeft;".into()},
        ModuleSource{source:"test:///Right.rsc".into(),code:"module Right import Shared; import MissingRight;".into()},
    ];
    let result = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "initialized;",
        &sources[0].source,
        &sources,
        &Default::default(),
        &|| false,
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    let names: std::collections::BTreeSet<_> = result
        .missing_modules
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(names, ["Shared", "MissingLeft", "MissingRight"].into());
    assert_eq!(result.missing_modules.len(), 3);
    for missing in result.missing_modules {
        let input = sources
            .iter()
            .find(|s| s.source == missing.location.source)
            .unwrap();
        let text: String = input
            .code
            .chars()
            .skip(missing.location.offset)
            .take(missing.location.length)
            .collect();
        assert!(text.contains(&missing.name), "{missing:?}");
    }
    let result = session.evaluate("test:///state", "initialized;");
    assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredVariable");
    assert_eq!(result.output, "");
}
use std::collections::BTreeMap;
fn sources(code: &str) -> Vec<ModuleSource> {
    vec![ModuleSource {
        source: "workspace:///Main.rsc".into(),
        code: code.into(),
    }]
}
#[test]
fn missing_sources_are_structured_and_preparation_has_no_effects() {
    let mut session = Session::new();
    let mut input = sources("module Main import Dependency; public int initialized=1/0;");
    let prepared = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "unknown();",
        &input[0].source,
        &input,
        &BTreeMap::new(),
        &|| false,
    );
    assert!(prepared.diagnostic.is_none(), "{prepared:?}");
    assert_eq!(prepared.missing_modules.len(), 1);
    assert_eq!(prepared.missing_modules[0].name, "Dependency");
    assert_eq!(prepared.missing_modules[0].location.source, input[0].source);
    assert!(session
        .evaluate("test:///uninitialized", "initialized;")
        .diagnostic
        .is_some());
    input.push(ModuleSource {
        source: "workspace:///Dependency.rsc".into(),
        code: "module Dependency".into(),
    });
    let prepared = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "unknown();",
        &input[0].source,
        &input,
        &BTreeMap::new(),
        &|| false,
    );
    assert!(prepared.diagnostic.is_none(), "{prepared:?}");
    assert!(prepared.missing_modules.is_empty());
    let evaluated = session.evaluate_workspace_with_interrupt(
        "test:///run",
        "unknown();",
        &input[0].source,
        &input,
        &|| false,
    );
    assert_eq!(
        evaluated.result.diagnostic.unwrap().kind,
        "ArithmeticException"
    );
}
#[test]
fn standard_sources_are_bundled_and_do_not_require_external_sources() {
    let mut session = Session::new();
    let input=sources("module Main import lang::std::Id; import ParseTree; bool check()=\"<parse(#Id,\"abc\")>\"==\"abc\";");
    let prepared = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "check();",
        &input[0].source,
        &input,
        &BTreeMap::new(),
        &|| false,
    );
    assert!(prepared.diagnostic.is_none(), "{prepared:?}");
    assert!(prepared.missing_modules.is_empty());
    let result = session.evaluate_workspace_with_interrupt(
        "test:///run",
        "check();",
        &input[0].source,
        &input,
        &|| false,
    );
    assert!(result.result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.result.value.as_deref(), Some("true"));
    let mut repl = Session::new();
    for code in [
        "import lang::std::Id;",
        "import ParseTree;",
        "parse(#Id,\"abc\");",
    ] {
        let result = repl.evaluate("test:///repl", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
}
#[test]
fn fetched_names_are_checked_by_the_rust_parser() {
    let session = Session::new();
    let input = sources("module Wrong");
    let expected = BTreeMap::from([(input[0].source.clone(), "Main".into())]);
    let prepared = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "",
        &input[0].source,
        &input,
        &expected,
        &|| false,
    );
    assert_eq!(prepared.diagnostic.unwrap().kind, "ModuleNameMismatch");
    assert!(prepared.missing_modules.is_empty());
}
#[test]
fn invalid_or_interrupted_preparation_keeps_repl_bindings() {
    let mut session = Session::new();
    session.evaluate("test:///repl", "int retained=7;");
    let input = sources("module Main public int initialized=1;");
    let prepared = session.prepare_workspace_with_interrupt(
        "test:///prepare",
        "retained=0;",
        &input[0].source,
        &input,
        &BTreeMap::new(),
        &|| true,
    );
    assert_eq!(prepared.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///repl", "retained;")
            .value
            .as_deref(),
        Some("7")
    );
}

#[test]
fn comments_do_not_extend_blocks_or_module_declarations() {
    let source = "workspace:///CheckerComments.rsc";
    let modules = [ModuleSource {
        source: source.into(),
        code: include_str!("../experiments/checker-comments/CheckerComments.rsc").into(),
    }];
    let mut session = Session::new();
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///checker-comments",
            "check();",
            source,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}
