use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn selected_reference_and_upstream_cases_match_native_execution() {
    let suite: Value =
        serde_json::from_str(include_str!("../experiments/traversal/checks.json")).unwrap();
    let mut session = Session::new();
    let mut checks = 0;
    let mut errors = 0;
    let mut limits = 0;
    let mut failures = Vec::new();
    for group in suite["groups"].as_array().unwrap() {
        session.reset();
        let modules: Vec<ModuleSource> = group
            .get("modules")
            .map(|m| serde_json::from_value(m.clone()).unwrap())
            .unwrap_or_default();
        for case in group["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let source = format!("test:///repl/{name}");
            let command = case["code"].as_str().unwrap();
            let actual = if let Some(active) = group["active"].as_str() {
                session
                    .evaluate_workspace_with_interrupt(&source, command, active, &modules, &|| {
                        false
                    })
                    .result
            } else {
                session.evaluate(&source, command)
            };
            if let Some(kinds) = case["errorKinds"].as_array() {
                errors += 1;
                limits += usize::from(case.get("referenceLimit").is_some());
                let Some(diagnostic) = actual.diagnostic.as_ref() else {
                    failures.push(format!("{name}: expected {kinds:?}, got {actual:?}"));
                    continue;
                };
                if !kinds
                    .iter()
                    .any(|kind| kind.as_str() == Some(&diagnostic.kind))
                {
                    failures.push(format!("{name}: expected {kinds:?}, got {actual:?}"));
                }
                if let Some(location) = case["referenceLocation"].as_str() {
                    let raw = location.split("|(").nth(1).unwrap();
                    let parts: Vec<_> = raw.split(',').collect();
                    let offset: usize = parts[0].parse().unwrap();
                    let length: usize = parts[1].parse().unwrap();
                    let expected_source = if location.starts_with("|file:") {
                        group["active"].as_str().unwrap()
                    } else {
                        &source
                    };
                    if diagnostic.location.source != expected_source
                        || diagnostic.location.offset != offset
                        || diagnostic.location.length != length
                    {
                        failures.push(format!("{name}: expected {expected_source} span {offset},{length}, got {diagnostic:?}"));
                    }
                }
            } else if actual.diagnostic.is_some()
                || actual.value.as_deref() != case["value"].as_str()
            {
                failures.push(format!(
                    "{name}: expected {}, got {actual:?}",
                    case["value"]
                ));
            }
            checks += 1;
        }
    }
    assert_eq!(checks, 161);
    assert_eq!(errors, 34);
    assert_eq!(limits, 14);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
