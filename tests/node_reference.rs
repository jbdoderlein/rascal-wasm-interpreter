use rascal_wasm_interpreter::Session;
use serde_json::Value;

#[test]
fn node_reference_observations_match_native_execution() {
    let suite: Value =
        serde_json::from_str(include_str!("../experiments/nodes/checks.json")).unwrap();
    let mut checks = 0;
    let mut errors = 0;
    let mut limits = 0;
    for group in suite["groups"].as_array().unwrap() {
        let mut session = Session::new();
        for case in group["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let source = format!("test:///repl/{name}");
            let actual = session.evaluate(&source, case["code"].as_str().unwrap());
            if let Some(kind) = case["error"].as_str() {
                errors += 1;
                limits += usize::from(case.get("referenceLimit").is_some());
                let d = actual.diagnostic.expect(name);
                assert_eq!(d.kind, kind, "{name}: {d:?}");
                if let Some(location) = case["referenceLocation"].as_str() {
                    let (source, raw) = location[1..].split_once("|(").unwrap();
                    let parts: Vec<_> = raw.split(',').collect();
                    assert_eq!(d.location.source, source, "{name}: {d:?}");
                    assert_eq!(
                        d.location.offset,
                        parts[0].parse::<usize>().unwrap(),
                        "{name}"
                    );
                    assert_eq!(
                        d.location.length,
                        parts[1].parse::<usize>().unwrap(),
                        "{name}"
                    );
                }
            } else {
                assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
                assert_eq!(actual.value.as_deref(), case["value"].as_str(), "{name}");
            }
            checks += 1;
        }
    }
    assert_eq!(checks, 92);
    assert_eq!(errors, 15);
    assert_eq!(limits, 1);
}
