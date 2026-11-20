use rascal_wasm_interpreter::Session;
use std::time::Instant;

#[test]
fn message_write_matches_pinned_jvm_values_errors_and_ranges() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/message-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/message-reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let started = Instant::now();
    let mut session = Session::new();
    let mut failures = Vec::new();
    let mut observations = Vec::new();
    for (case, expected) in cases.iter().zip(reference) {
        assert_eq!(expected["passed"], true, "{expected}");
        assert_eq!(case["command"], expected["command"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{}", case["name"].as_str().unwrap());
        let case_started = Instant::now();
        let actual = session.evaluate(&source, case["command"].as_str().unwrap());
        let elapsed_ms = case_started.elapsed().as_secs_f64() * 1000.0;
        let previous_failures = failures.len();
        if let Some(kind) = case["expectedError"].as_str() {
            if let Some(error) = actual.diagnostic.as_ref() {
                if error.kind != kind {
                    failures.push(format!("{}: expected {kind}, got {error:?}", case["name"]));
                }
                if let Some(location) = expected.get("sourceLocation") {
                    let actual_location = serde_json::to_value(&error.location).unwrap();
                    if actual_location != *location {
                        failures.push(format!(
                            "{}: expected location {location}, got {actual_location}",
                            case["name"]
                        ));
                    }
                } else {
                    failures.push(format!(
                        "{}: the JVM error has no source range",
                        case["name"]
                    ));
                }
            } else {
                failures.push(format!("{}: expected {kind}, got {actual:?}", case["name"]));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{}: expected {}, got {actual:?}",
                case["name"], expected["actual"]
            ));
        }
        observations.push(serde_json::json!({
            "name": case["name"],
            "command": case["command"],
            "expected": expected,
            "actual": actual,
            "elapsedMs": elapsed_ms,
            "passed": failures.len() == previous_failures,
        }));
        // Do not report dependent calls as failures if their import failed.
        if case["command"] == "import Message;" && actual.diagnostic.is_some() {
            break;
        }
    }
    let report = serde_json::json!({
        "passed": failures.is_empty(),
        "totalCases": cases.len(),
        "executedCases": observations.len(),
        "unexecutedCases": cases[observations.len()..].iter().map(|case| &case["name"]).collect::<Vec<_>>(),
        "elapsedMs": started.elapsed().as_secs_f64() * 1000.0,
        "cases": observations,
        "failures": failures,
    });
    std::fs::write(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/experiments/spacetime-dsls/message-native-results.json"
        ),
        serde_json::to_string_pretty(&report).unwrap() + "\n",
    )
    .unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn message_import_loads_the_owned_source_and_retains_keyword_roots() {
    let mut session = Session::new();
    for command in [
        "import Message;",
        "str(list[Message]) saved=write;",
        "saved([error(\"bad\",|test:///root/a|)],projectRoot=|test:///root|);",
    ] {
        let result = session.evaluate("test:///messages", command);
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        if command.starts_with("saved(") {
            assert_eq!(result.value.as_deref(), Some("\"[ERROR] a: bad\\n\""));
        }
    }
}
