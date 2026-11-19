use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn relation_functions_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/relation-library/results.json")).unwrap();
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
                "test:///relation-library",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!("{}: {result:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
