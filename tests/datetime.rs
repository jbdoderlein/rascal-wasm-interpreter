use rascal_wasm_interpreter::{ModuleSource, Session};
#[test]
fn datetime_values_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/datetime/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/datetime/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///DateTimeCases.rsc".into(),
            code: include_str!("../experiments/datetime/DateTimeCases.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(observed["passed"], true, "{observed}");
        assert_eq!(case["command"], observed["command"]);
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
            let error = result.diagnostic.expect(name);
            assert_eq!(error.kind, kind, "{name}: {error:?}");
            assert_eq!(error.location.source, format!("test:///repl/{name}"));
            let location = observed["errorLocation"].as_str().unwrap();
            let fields: Vec<_> = location.split("|(").nth(1).unwrap().split(',').collect();
            assert_eq!(
                error.location.offset,
                fields[0].parse::<usize>().unwrap(),
                "{name}"
            );
            assert_eq!(
                error.location.length,
                fields[1].parse::<usize>().unwrap(),
                "{name}"
            );
            assert_eq!(error.location.begin.line, 1);
            assert_eq!(error.location.begin.column, error.location.offset);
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

#[test]
fn host_default_timezone_is_not_silently_assumed() {
    let mut session = Session::new();
    let result = session.evaluate("test:///floating-datetime", "$2024-02-29T12:34:56.789$;");
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "UnsupportedOperation");
    assert!(error.message.contains("timezone"));
    assert_eq!(
        session
            .evaluate("test:///datetime-recovery", "1+1;")
            .value
            .as_deref(),
        Some("2")
    );
}
