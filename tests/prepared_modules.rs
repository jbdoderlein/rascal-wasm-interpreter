use rascal_wasm_interpreter::{prepare_module_artifact, ModuleSource, Session};

fn modules(answer: &str) -> [ModuleSource; 2] {
    [
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main import Helper; int ask() = answer();".into(),
        },
        ModuleSource {
            source: "workspace:///Helper.rsc".into(),
            code: format!("module Helper int answer() = {answer};"),
        },
    ]
}

fn ask(session: &mut Session, modules: &[ModuleSource]) -> Option<String> {
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///prepared",
            "ask() + ask();",
            &modules[0].source,
            modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    result.value
}

#[test]
fn prepared_modules_apply_only_to_the_source_that_was_parsed() {
    let original = modules("1");
    let artifact = prepare_module_artifact(&original).unwrap();
    let mut session = Session::new();
    session.load_prepared_modules(&artifact).unwrap();
    assert_eq!(ask(&mut session, &original).as_deref(), Some("2"));
    // The same URI has new text. The imported function lookup must also change.
    assert_eq!(ask(&mut session, &modules("2")).as_deref(), Some("4"));
    session.reset();
    assert_eq!(ask(&mut session, &original).as_deref(), Some("2"));
}

#[test]
fn invalid_prepared_modules_are_rejected() {
    let error = Session::new()
        .load_prepared_modules(b"not gzip")
        .unwrap_err();
    assert!(error.starts_with("Cannot decompress"), "{error}");
}
