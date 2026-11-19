use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn relation_closure_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-closure/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-closure/results.json")).unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [ModuleSource {
        source: "test:///Main.rsc".into(),
        code: "module Main".into(),
    }];
    let mut session = Session::new();
    let mut failures = vec![];
    for (case, reference) in cases.iter().zip(&reference) {
        assert_eq!(case["command"], reference["command"]);
        assert_eq!(reference["passed"], true, "{reference}");
        if case["freshSession"] == true {
            session.reset();
        }
        let code = case["command"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///relation-closure",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(error) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            match result.diagnostic {
                Some(diagnostic)
                    if diagnostic.kind == error
                        && diagnostic.location.source == "test:///relation-closure" => {}
                other => failures.push(format!("{}: {other:?}", case["name"])),
            }
        } else if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!("{}: {result:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn interrupted_closures_and_result_limits_keep_the_input_and_session() {
    for (declaration, prepared, code) in [
        (
            "rel[int,int] edges={};",
            "edges={<x,x+1>|x<-[0..500]};",
            "edges+;",
        ),
        (
            "lrel[int,int] edges=[];",
            "edges=[<x,x+1>|x<-[0..25]];",
            "edges+;",
        ),
    ] {
        let mut session = Session::new();
        for code in ["int kept=7;", declaration] {
            let result = session.evaluate("test:///closure-interrupt", code);
            assert!(result.diagnostic.is_none(), "{result:?}");
        }
        let baseline = Cell::new(0);
        let result = session.evaluate_with_interrupt("test:///closure-interrupt", code, &|| {
            baseline.set(baseline.get() + 1);
            false
        });
        assert!(result.diagnostic.is_none(), "{result:?}");
        let result = session.evaluate("test:///closure-interrupt", prepared);
        assert!(result.diagnostic.is_none(), "{result:?}");
        let polls = Cell::new(0);
        let result = session.evaluate_with_interrupt("test:///closure-interrupt", code, &|| {
            polls.set(polls.get() + 1);
            polls.get() > baseline.get() + 5000
        });
        assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
        assert_eq!(
            session
                .evaluate("test:///closure-interrupt", "kept;")
                .value
                .as_deref(),
            Some("7")
        );
        if declaration.starts_with("rel[") {
            assert_eq!(
                session
                    .evaluate("test:///closure-interrupt", "edges=={<x,x+1>|x<-[0..500]};")
                    .value
                    .as_deref(),
                Some("true")
            );
            assert_eq!(
                session
                    .evaluate("test:///closure-interrupt", code)
                    .diagnostic
                    .unwrap()
                    .kind,
                "ResourceLimit"
            );
        } else {
            assert_eq!(
                session
                    .evaluate("test:///closure-interrupt", "edges==[<x,x+1>|x<-[0..25]];")
                    .value
                    .as_deref(),
                Some("true")
            );
        }
    }
}
