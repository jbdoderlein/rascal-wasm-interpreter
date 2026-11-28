use rascal_wasm_interpreter::{Location, ModuleSource, Position, Session, Source, Span};
use serde_json::Value;

fn reference_location(location: &Value) -> Location {
    let number = |key: &str| location[key].as_u64().unwrap() as usize;
    Location {
        source: location["uri"].as_str().unwrap().into(),
        offset: number("offset"),
        length: number("length"),
        begin: Position {
            line: number("beginLine"),
            column: number("beginColumn"),
        },
        end: Position {
            line: number("endLine"),
            column: number("endColumn"),
        },
    }
}

#[test]
fn visible_datatype_extension_fields_match_jvm_reads_and_updates() {
    let reference: Value = serde_json::from_str(include_str!(
        "../experiments/checker-feasibility/checker-distributed-field.json"
    ))
    .unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(reference["modules"].clone()).unwrap();
    let mut session = Session::new();
    let run = |session: &mut Session, code: &str| {
        session
            .evaluate_workspace_with_interrupt(
                "test:///datatype-extension",
                code,
                "workspace:///FieldExtension.rsc",
                &modules,
                &|| false,
            )
            .result
    };
    for case in reference["cases"].as_array().unwrap() {
        if !matches!(
            case["name"].as_str().unwrap(),
            "read-explicit" | "caller-explicit" | "update"
        ) {
            continue;
        }
        let result = run(&mut session, case["command"].as_str().unwrap());
        assert!(result.diagnostic.is_none(), "{case}: {result:?}");
        assert_eq!(result.value.as_deref(), case["jvm"].as_str());
    }
    for case in reference["jvmVisibility"].as_array().unwrap() {
        let result = run(&mut session, case["command"].as_str().unwrap());
        if let Some(kind) = case["error"].as_str() {
            assert_eq!(
                result.diagnostic.as_ref().map(|d| d.kind.as_str()),
                Some(kind)
            );
            assert_eq!(
                result.diagnostic.unwrap().location.source,
                "test:///datatype-extension"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{case}: {result:?}");
            assert_eq!(result.value.as_deref(), case["actual"].as_str());
        }
    }
}

fn describe_location(location: &Location, input: &Source) -> String {
    let text = input.slice(Span {
        start: location.offset,
        end: location.offset + location.length,
    });
    format!(
        "{} ({},{},<{},{}>,<{},{}>) text={text:?}",
        location.source,
        location.offset,
        location.length,
        location.begin.line,
        location.begin.column,
        location.end.line,
        location.end.column,
    )
}

#[test]
fn fields_match_all_ordered_pinned_jvm_cases_and_error_locations() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../experiments/reference/field-cases.json")).unwrap();
    let observations: Vec<Value> =
        serde_json::from_str(include_str!("../experiments/reference/field-results.json")).unwrap();
    assert_eq!(cases.len(), 50);
    assert_eq!(observations.len(), 50);

    let mut session = Session::new();
    let mut result_mismatches = Vec::new();
    let mut location_mismatches = Vec::new();
    let mut language_errors = 0;
    let mut observer_errors = 0;
    let mut successful_values = 0;
    let mut locations = 0;
    let mut fresh_sessions = 0;

    for (case, reference) in cases.iter().zip(&observations) {
        assert_eq!(case["name"], reference["name"]);
        assert_eq!(reference["passed"], true);
        assert_eq!(case["sourceLocation"], reference["sourceLocation"]);
        assert_eq!(case["expectedLanguageError"], reference["languageError"]);
        let name = case["name"].as_str().unwrap();
        let code = case["command"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let input = Source::new(&source, code);
        if case["freshSession"] == true {
            session = Session::new();
            fresh_sessions += 1;
        }

        // Keep the session after each result, including a failed command.
        let actual = session.evaluate(&source, code);
        let expected_error = if case["observerOnly"] == true {
            observer_errors += 1;
            assert_eq!(case["category"], "reference-issue");
            assert_eq!(reference["error"], "IllegalOperationException");
            assert!(reference["sourceLocation"].is_null());
            // The recorded host error has no Rascal error or error location.
            Some("UnsupportedOperation")
        } else {
            case["expectedLanguageError"].as_str()
        };
        if let Some(kind) = expected_error {
            if case["observerOnly"] != true {
                language_errors += 1;
            }
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind)
                || actual.value.is_some()
            {
                result_mismatches.push(format!("{name}: expected error {kind}, got {actual:?}"));
            }
        } else {
            successful_values += 1;
            // The cases compare unordered values with Rascal == and return booleans.
            let expected = reference["actual"].as_str().unwrap();
            assert_eq!(case["expected"].as_str(), Some(expected));
            if actual.diagnostic.is_some() || actual.value.as_deref().unwrap_or("void") != expected
            {
                result_mismatches.push(format!(
                    "{name}: expected value {expected:?}, got {actual:?}"
                ));
            }
        }
        if !actual.output.is_empty() {
            result_mismatches.push(format!(
                "{name}: expected no output, got {:?}",
                actual.output
            ));
        }

        if reference["sourceLocation"].is_object() {
            locations += 1;
            let expected = reference_location(&reference["sourceLocation"]);
            assert_eq!(expected.source, source, "{name}");
            let span = Span {
                start: expected.offset,
                end: expected.offset + expected.length,
            };
            assert_eq!(input.location(span).as_ref(), Some(&expected), "{name}");
            assert_eq!(
                input.slice(span),
                case["expectedSpanText"].as_str(),
                "{name}"
            );
            match &actual.diagnostic {
                Some(diagnostic) if diagnostic.location == expected => {}
                Some(diagnostic) => location_mismatches.push(format!(
                    "{name}: expected {}; got {} ({})",
                    describe_location(&expected, &input),
                    describe_location(&diagnostic.location, &input),
                    diagnostic.kind,
                )),
                None => location_mismatches.push(format!(
                    "{name}: expected {}; got no diagnostic",
                    describe_location(&expected, &input),
                )),
            }
        }
    }

    assert_eq!(fresh_sessions, 20);
    assert_eq!(successful_values, 27);
    assert_eq!(language_errors, 22);
    assert_eq!(observer_errors, 1);
    assert_eq!(locations, 22);
    assert!(
        result_mismatches.is_empty() && location_mismatches.is_empty(),
        "Field result mismatches ({}):\n{}\nField location mismatches ({}/22):\n{}",
        result_mismatches.len(),
        result_mismatches.join("\n"),
        location_mismatches.len(),
        location_mismatches.join("\n"),
    );
}

#[test]
fn closures_in_adt_fields_retain_captured_scopes_across_commands_and_updates() {
    let mut session = Session::new();
    for (code, expected) in [
        ("data FieldCounter = counter(int() next);", None),
        (
            "FieldCounter makeCounter(int initial) { tuple[int n,str text] state=<initial,\"kept\">; return counter(int(){state.n+=1; return state.n;}); }",
            None,
        ),
        ("FieldCounter current=makeCounter(10);", None),
        ("current.next()", Some("11")),
        ("prior=current;", None),
        ("current=current[next=makeCounter(40).next];", None),
        ("current.next()", Some("41")),
        ("prior.next()", Some("12")),
        ("current.next()", Some("42")),
        ("prior.next()", Some("13")),
    ] {
        let result = session.evaluate("test:///fields/closure", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(expected), "{code}");
        }
    }
    let result = session.evaluate("test:///fields/closure", "state");
    assert_eq!(
        result.diagnostic.as_ref().map(|d| d.kind.as_str()),
        Some("UndeclaredVariable"),
        "{result:?}"
    );
}
