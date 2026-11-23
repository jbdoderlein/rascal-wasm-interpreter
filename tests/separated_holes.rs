use rascal_wasm_interpreter::{ModuleSource, Session};

fn modules() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///LocalHoles.rsc".into(),
            code: include_str!("../experiments/separated-holes/LocalHoles.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///FixedHoles.rsc".into(),
            code: include_str!("../experiments/separated-holes/FixedHoles.rsc").into(),
        },
    ]
}

#[test]
fn separated_holes_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/separated-holes/cases.json")).unwrap();
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/separated-holes/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let modules = modules();
    for (case, observation) in cases.iter().zip(observations) {
        assert_eq!(observation["passed"], true, "{observation}");
        assert_eq!(case["command"], observation["command"]);
        let name = case["name"].as_str().unwrap();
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
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}");
            assert!(diagnostic.location.source.ends_with("LocalHoles.rsc"));
            let location = observation["errorLocation"].as_str().unwrap();
            let fields: Vec<_> = location.split("|(").nth(1).unwrap().split(',').collect();
            assert_eq!(
                diagnostic.location.offset,
                fields[0].parse::<usize>().unwrap(),
                "{name}"
            );
            assert_eq!(
                diagnostic.location.length,
                fields[1].parse::<usize>().unwrap(),
                "{name}"
            );
            continue;
        }
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}"
        );
    }
}
