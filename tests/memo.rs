use rascal_wasm_interpreter::{ModuleSource, Session};
fn modules() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///MemoCases.rsc".into(),
            code: include_str!("../experiments/memo/MemoCases.rsc").into(),
        },
    ]
}
#[test]
fn memoized_calls_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/memo/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/memo/reference-results.json")).unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    let modules = modules();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true, "{observed}");
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///memo",
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{}: {result:?}", case["name"]);
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn retained_functions_keep_their_cache_across_reload_and_reset_clears_it() {
    let mut session = Session::new();
    let mut sources = vec![ModuleSource {
        source: "workspace:///ReloadMemo.rsc".into(),
        code: "module ReloadMemo int calls=0; @memo int f(int x){calls+=1;return calls+0;}".into(),
    }];
    fn run(
        session: &mut Session,
        sources: &[ModuleSource],
        code: &str,
    ) -> rascal_wasm_interpreter::Evaluation {
        session
            .evaluate_workspace_with_interrupt(
                "test:///memo-reload",
                code,
                &sources[0].source,
                sources,
                &|| false,
            )
            .result
    }
    for (code, value) in [
        ("saved=f;", None),
        ("f(1);", Some("1")),
        ("f(1);", Some("1")),
    ] {
        let r = run(&mut session, &sources, code);
        assert!(r.diagnostic.is_none(), "{r:?}");
        if let Some(v) = value {
            assert_eq!(r.value.as_deref(), Some(v));
        }
    }
    sources[0].code = sources[0].code.replace("calls+0", "calls+100");
    for (code, value) in [
        ("f(1);", "101"),
        ("saved(1);", "1"),
        ("saved(2);", "2"),
        ("f(1);", "101"),
    ] {
        let r = run(&mut session, &sources, code);
        assert!(r.diagnostic.is_none(), "{r:?}");
        assert_eq!(r.value.as_deref(), Some(value));
    }
    session.reset();
    let r = run(&mut session, &sources, "f(1);");
    assert!(r.diagnostic.is_none(), "{r:?}");
    assert_eq!(r.value.as_deref(), Some("101"));
    assert_eq!(
        session
            .evaluate("test:///memo-reset", "saved;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn interrupted_results_are_not_cached_and_completed_writes_survive() {
    use std::cell::Cell;
    let mut session = Session::new();
    let sources=[ModuleSource{source:"workspace:///MemoInterrupt.rsc".into(),code:"module MemoInterrupt int writes=0; bool running=true; @memo int compute(int x){writes+=1;while(running){;} return writes;} int count()=writes; void stop(){running=false;}".into()}];
    let source = &sources[0].source;
    let setup = session
        .evaluate_workspace_with_interrupt("test:///memo-setup", "1;", source, &sources, &|| false)
        .result;
    assert!(setup.diagnostic.is_none(), "{setup:?}");
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///memo-interrupt", "compute(1);", &|| {
        polls.set(polls.get() + 1);
        polls.get() >= 50000
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///memo-progress", "count();")
            .value
            .as_deref(),
        Some("1")
    );
    assert!(session
        .evaluate("test:///memo-stop", "stop();")
        .diagnostic
        .is_none());
    for code in ["compute(1);", "compute(1);", "count();"] {
        let r = session.evaluate("test:///memo-recover", code);
        assert!(r.diagnostic.is_none(), "{r:?}");
        assert_eq!(r.value.as_deref(), Some("2"));
    }
}
