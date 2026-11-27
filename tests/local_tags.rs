use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn local_tags_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/local-tags/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/local-tags/reference-results.json"
    ))
    .unwrap();
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///LocalTags.rsc".into(),
            code: include_str!("../experiments/local-tags/LocalTags.rsc").into(),
        },
    ];
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}"
        );
    }
}
