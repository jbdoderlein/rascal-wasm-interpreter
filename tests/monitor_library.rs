use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn headless_monitor_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/monitor-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/monitor-library/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///MonitorChecks.rsc".into(),
            code: include_str!("../experiments/monitor-library/MonitorChecks.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true, "{observed}");
        let actual = session
            .evaluate_workspace_with_interrupt(
                "test:///monitor",
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(actual.diagnostic.is_none(), "{}: {actual:?}", case["name"]);
        assert_eq!(
            actual.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{}",
            case["name"]
        );
        assert_eq!(actual.output, "");
    }
}

#[test]
fn interrupting_a_job_preserves_completed_writes_and_recovers() {
    use std::cell::Cell;
    let mut session = Session::new();
    for code in [
        "import util::Monitor;",
        "int completed=0;",
        r#"void spin(){ voidJob("loop",void(){while(true){completed+=1;}}); }"#,
    ] {
        let result = session.evaluate("test:///monitor-setup", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    let polls = Cell::new(0);
    let stopped = session.evaluate_with_interrupt("test:///monitor-loop", "spin();", &|| {
        polls.set(polls.get() + 1);
        // Parsing and the first job call use about 5000 polls. Leave room for loop iterations.
        polls.get() >= 50000
    });
    assert_eq!(stopped.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///monitor-recovery", "completed > 0;")
            .value
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        session
            .evaluate("test:///monitor-recovery", "jobEnd(\"loop\");")
            .value
            .as_deref(),
        Some("0")
    );
    session.reset();
    assert_eq!(
        session
            .evaluate("test:///monitor-reset", "completed;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}
