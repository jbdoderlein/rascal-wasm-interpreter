use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn extended_keyword_definitions_and_overloads_match_the_pinned_jvm() {
    let active = "workspace:///Shell.rsc";
    let modules = [
        ("Shell", "module Shell"),
        (
            "ModelBase",
            include_str!("../experiments/extended-reification/ModelBase.rsc"),
        ),
        (
            "ModelExtension",
            include_str!("../experiments/extended-reification/ModelExtension.rsc"),
        ),
    ]
    .map(|(name, code)| ModuleSource {
        source: format!("workspace:///{name}.rsc"),
        code: code.into(),
    });
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/extended-reification/reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["passed"], true, "{case}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///extended-reification/{name}"),
                case["command"].as_str().unwrap(),
                active,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["actual"],
            "{name}"
        );
    }
}
