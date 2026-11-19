use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn higher_order_result_types_match_the_selected_jvm_cases() {
    let modules = [ModuleSource {
        source: "test:///OpenResults.rsc".into(),
        code: include_str!("../experiments/open-function-results/fixtures/OpenResults.rsc").into(),
    }];
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/open-function-results/cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/open-function-results/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference).skip(1) {
        assert_eq!(observation["command"], case["command"]);
        assert_eq!(observation["passed"], true);
        let code = case["command"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///open-results",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(expected) = case["expectedError"].as_str() {
            let error = result.diagnostic.unwrap();
            assert_eq!(error.kind, expected);
            assert_eq!(error.location.source, modules[0].source);
        } else {
            assert!(result.diagnostic.is_none(), "{code}: {result:?}");
            assert_eq!(result.value.as_deref(), case["expected"].as_str());
        }
    }
}
