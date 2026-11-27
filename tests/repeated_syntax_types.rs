use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn repeated_syntax_types_match_the_pinned_jvm() {
    let reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/repeated-syntax-types/reference-results.json"
    ))
    .unwrap();
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///RepeatedSyntax.rsc".into(),
            code: include_str!("../experiments/repeated-syntax-types/RepeatedSyntax.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for case in reference {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["passed"], true, "{name}: {case}");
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
        if let Some(kind) = case["error"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}");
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
