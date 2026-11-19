use rascal_wasm_interpreter::Session;
#[test]
fn selected_locations_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/locations/cases.json")).unwrap();
    let mut session = Session::new();
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        if case["category"] == "acceptance" {
            continue;
        }
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if let Some(kind) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            if result.diagnostic.as_ref().map(|e| e.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}: {result:?}"));
            }
            if let Some(d) = &result.diagnostic {
                assert_eq!(d.location.source, source);
                assert!(d.location.offset + d.location.length <= code.chars().count());
            }
        } else if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!("{name}: expected {}: {result:?}", case["expected"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn locations_in_module_sources_and_dispatch() {
    use rascal_wasm_interpreter::ModuleSource;
    let suite: serde_json::Value =
        serde_json::from_str(include_str!("../experiments/locations/source-checks.json")).unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    let mut session = Session::new();
    for case in suite["cases"].as_array().unwrap() {
        let result = session.evaluate_workspace_with_interrupt(
            "test:///location-source",
            case["code"].as_str().unwrap(),
            suite["active"].as_str().unwrap(),
            &modules,
            &|| false,
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.result.value.as_deref(), Some("true"));
    }
}

#[test]
fn location_updates_survive_interruption_and_keep_old_values() {
    use std::cell::Cell;
    let mut session = Session::new();
    for code in ["loc saved=|memory:///a|(0,1);", "loc cursor=saved;"] {
        assert!(session
            .evaluate("test:///location-interrupt", code)
            .diagnostic
            .is_none());
    }
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///location-interrupt",
        "while(true){cursor=cursor[offset=cursor.offset+1];}",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 30_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    let result = session.evaluate(
        "test:///location-interrupt",
        "cursor.offset>0 && saved.offset==0;",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}
