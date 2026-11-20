use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn constructor_keyword_definitions_match_the_pinned_jvm() {
    let modules = [ModuleSource {
        source: "test:///KeywordDefinitions.rsc".into(),
        code: include_str!(
            "../experiments/spacetime-dsls/reification-modules/KeywordDefinitions.rsc"
        )
        .into(),
    }];
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/reification-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/reification-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        assert_eq!(case["command"], observation["command"]);
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["runtimeExpectedError"].as_str() {
            let error = result.diagnostic.as_ref().expect(name);
            assert_eq!(error.kind, kind, "{name}: {result:?}");
            assert_eq!(error.message, case["runtimeMessage"].as_str().unwrap());
            assert_eq!(error.location.source, format!("test:///repl/{name}"));
            assert_eq!(error.location.offset, 0);
            assert_eq!(
                error.location.length,
                case["command"]
                    .as_str()
                    .unwrap()
                    .split(".definitions")
                    .next()
                    .unwrap()
                    .len()
            );
            continue;
        }
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        // Rascal equality compares the complete definitions structurally.
        // Map and alternative-set order do not affect this comparison.
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}: {result:?}"
        );
    }
}
