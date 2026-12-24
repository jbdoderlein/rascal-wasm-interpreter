use rascal_wasm_interpreter::{ModuleSource, Session};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    name: String,
    command: String,
    expected: String,
}

#[test]
fn implode_matches_the_pinned_jvm() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../experiments/implode/cases.json")).unwrap();
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///ImplodeCases.rsc".into(),
            code: include_str!("../experiments/implode/ImplodeCases.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for case in cases {
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{}", case.name),
                &case.command,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{}: {result:?}", case.name);
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case.expected,
            "{}",
            case.name
        );
    }
}
