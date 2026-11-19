use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;
#[test]
fn tag_adaptations_enumeration_and_unchanged_salix_match_references() {
    let suite: Value =
        serde_json::from_str(include_str!("../experiments/module-tags/checks.json")).unwrap();
    let mut checks = 0;
    for group in suite["groups"].as_array().unwrap() {
        let mut session = Session::new();
        for case in group["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let source = format!("test:///repl/{name}");
            let code = case["code"].as_str().unwrap();
            let result = if let Some(active) = group["active"].as_str() {
                let modules: Vec<ModuleSource> =
                    serde_json::from_value(group["modules"].clone()).unwrap();
                session
                    .evaluate_workspace_with_interrupt(&source, code, active, &modules, &|| false)
                    .result
            } else {
                session.evaluate(&source, code)
            };
            if let Some(kind) = case["error"].as_str() {
                let d = result.diagnostic.expect(name);
                assert_eq!(d.kind, kind, "{name}: {d:?}");
                let location = case["referenceLocation"].as_str().unwrap();
                let (source, raw) = location[1..].split_once("|(").unwrap();
                let parts: Vec<_> = raw.split(',').collect();
                assert_eq!(d.location.source, source, "{name}");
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
            } else {
                assert!(result.diagnostic.is_none(), "{name}: {result:?}");
                assert_eq!(result.value.as_deref(), case["value"].as_str(), "{name}");
            }
            checks += 1;
        }
    }
    assert_eq!(checks, 54);
}
