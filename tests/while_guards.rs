use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn while_guards_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/while-guards/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/while-guards/reference-results.json"
    ))
    .unwrap();
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///WhileGuards.rsc".into(),
            code: include_str!("../experiments/while-guards/WhileGuards.rsc").into(),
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
        if let Some(kind) = case["expectedError"].as_str() {
            let error = result.diagnostic.expect(name);
            assert_eq!(error.kind, kind, "{name}");
            assert_eq!(error.location.source, modules[1].source);
            let (offset, length) = observation["errorLocation"]
                .as_str()
                .unwrap()
                .split_once("|(")
                .and_then(|(_, span)| {
                    let mut parts = span.split(',');
                    Some((
                        parts.next()?.parse::<usize>().ok()?,
                        parts.next()?.parse::<usize>().ok()?,
                    ))
                })
                .unwrap();
            assert_eq!(error.location.offset, offset);
            assert_eq!(error.location.length, length);
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}
