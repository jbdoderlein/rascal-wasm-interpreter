use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn selected_callable_reference_cases_match_native_execution() {
    let suite: Value =
        serde_json::from_str(include_str!("../experiments/callable-equality/checks.json")).unwrap();
    let mut checks = 0;
    for group in suite["groups"].as_array().unwrap() {
        let mut s = Session::new();
        for case in group["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let source = format!("test:///repl/{name}");
            let code = case["code"].as_str().unwrap();
            let actual = if let Some(active) = group["active"].as_str() {
                let modules: Vec<ModuleSource> =
                    serde_json::from_value(group["modules"].clone()).unwrap();
                s.evaluate_workspace_with_interrupt(&source, code, active, &modules, &|| false)
                    .result
            } else {
                s.evaluate(&source, code)
            };
            if let Some(error) = case["error"].as_str() {
                assert_eq!(
                    actual.diagnostic.as_ref().map(|d| d.kind.as_str()),
                    Some(error),
                    "{name}: {actual:?}"
                );
                let location = &actual.diagnostic.unwrap().location;
                assert_eq!(location.source, format!("test:///repl/{name}"));
                let raw = case["referenceLocation"]
                    .as_str()
                    .unwrap()
                    .split("|(")
                    .nth(1)
                    .unwrap();
                let parts: Vec<_> = raw.split(',').collect();
                assert_eq!(
                    location.offset,
                    parts[0].parse::<usize>().unwrap(),
                    "{name}"
                );
                assert_eq!(
                    location.length,
                    parts[1].parse::<usize>().unwrap(),
                    "{name}"
                );
            } else {
                assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
                assert_eq!(
                    actual.value.as_deref().unwrap_or("void"),
                    case["value"].as_str().unwrap(),
                    "{name}"
                );
            }
            checks += 1;
        }
    }
    assert_eq!(checks, 69);
}
