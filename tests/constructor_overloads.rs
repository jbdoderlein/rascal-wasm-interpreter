use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn same_arity_constructor_overloads_follow_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/constructor-overloads/reference-results.json"
    ))
    .unwrap();
    let active = "workspace:///Shell.rsc";
    let modules = [
        ModuleSource {
            source: active.into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///ConstructorCases.rsc".into(),
            code: include_str!("../experiments/constructor-overloads/ConstructorCases.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///constructor-overloads/{name}");
        assert_eq!(case["passed"], true, "{case}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                active,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["error"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, source, "{name}");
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
