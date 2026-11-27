use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn inherited_variables_and_constructor_exports_match_the_pinned_jvm() {
    let active = "workspace:///Shell.rsc";
    let modules = [
        ("Shell", "module Shell"),
        (
            "IgnoredBase",
            include_str!("../experiments/constructor-variable-names/IgnoredBase.rsc"),
        ),
        (
            "IgnoredExtension",
            include_str!("../experiments/constructor-variable-names/IgnoredExtension.rsc"),
        ),
    ]
    .map(|(name, code)| ModuleSource {
        source: format!("workspace:///{name}.rsc"),
        code: code.into(),
    });
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/constructor-variable-names/reference-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["passed"], true, "{case}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///constructor-variable-names/{name}"),
                case["command"].as_str().unwrap(),
                active,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["error"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(kind, "UnsupportedOperation", "{name}");
            assert_eq!(diagnostic.kind, "UnexpectedType", "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, modules[2].source);
            assert_eq!(diagnostic.location.length, 7);
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["actual"],
                "{name}"
            );
        }
    }
}
