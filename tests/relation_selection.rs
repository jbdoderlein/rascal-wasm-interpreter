use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn multiple_indices_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-selection/cases.json")).unwrap();
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/relation-selection/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let modules = [ModuleSource {
        source: "workspace:///SelectionCases.rsc".into(),
        code: include_str!("../experiments/relation-selection/SelectionCases.rsc").into(),
    }];
    for (case, observed) in cases.iter().zip(observations) {
        assert_eq!(observed["passed"], true, "{observed}");
        assert_eq!(case["command"], observed["command"]);
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["expectedError"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}");
            assert_eq!(diagnostic.location.source, source);
            let location = observed["errorLocation"].as_str().unwrap();
            let fields: Vec<_> = location.split("|(").nth(1).unwrap().split(',').collect();
            assert_eq!(
                diagnostic.location.offset,
                fields[0].parse::<usize>().unwrap(),
                "{name}"
            );
            assert_eq!(
                diagnostic.location.length,
                fields[1].parse::<usize>().unwrap(),
                "{name}"
            );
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
fn interrupted_selection_preserves_key_effects_and_recovers() {
    use std::cell::Cell;
    let mut session = Session::new();
    for code in [
        "lrel[int,int,int] rows=[<1,1,n>|n<-[0..4000]];",
        "int count=0;",
        "int touch(){count+=1;return 1;}",
        "int query(){list[int] result=rows[touch(),touch()];return 1;}",
    ] {
        let result = session.evaluate("test:///selection-setup", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    let polls = Cell::new(0);
    let baseline = session.evaluate_with_interrupt("test:///selection-run", "query();", &|| {
        polls.set(polls.get() + 1);
        false
    });
    assert!(baseline.diagnostic.is_none(), "{baseline:?}");
    let budget = polls.get() / 2;
    session.evaluate("test:///selection-clear", "count=0;");
    polls.set(0);
    let stopped = session.evaluate_with_interrupt("test:///selection-run", "query();", &|| {
        polls.set(polls.get() + 1);
        polls.get() >= budget
    });
    assert_eq!(stopped.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session
            .evaluate("test:///selection-effects", "count;")
            .value
            .as_deref(),
        Some("2")
    );
    assert_eq!(
        session
            .evaluate("test:///selection-run", "query();")
            .value
            .as_deref(),
        Some("1")
    );
    assert_eq!(
        session
            .evaluate("test:///selection-effects", "count;")
            .value
            .as_deref(),
        Some("4")
    );
}
