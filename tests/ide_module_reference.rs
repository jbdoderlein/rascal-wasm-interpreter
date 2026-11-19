use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn editor_module_values_follow_the_pinned_jvm() {
    let code = include_str!("../experiments/reference/modules/ide/ModuleBasics.rsc");
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/ide-module-cases.json"
    ))
    .unwrap();
    let reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/ide-module-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (index, (case, expected)) in cases.iter().zip(reference).enumerate() {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{}", case["name"]);
        let command = if index == 0 {
            ""
        } else {
            case["command"].as_str().unwrap()
        };
        let actual = session.evaluate_workspace_with_interrupt(
            "repl:///ide-module-reference",
            command,
            "workspace:///ide/ModuleBasics.rsc",
            &[ModuleSource {
                source: "workspace:///ide/ModuleBasics.rsc".into(),
                code: code.into(),
            }],
            &|| false,
        );
        if let Some(error) = expected["error"].as_str() {
            assert_eq!(
                actual.result.diagnostic.unwrap().kind,
                error,
                "{}",
                case["name"]
            );
        } else {
            assert!(actual.result.diagnostic.is_none(), "{actual:?}");
            assert_eq!(
                actual.result.value.as_deref().unwrap_or("void"),
                expected["actual"].as_str().unwrap(),
                "{}",
                case["name"]
            );
        }
    }
}
