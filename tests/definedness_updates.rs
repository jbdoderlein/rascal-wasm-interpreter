use rascal_wasm_interpreter::Session;

#[test]
fn definedness_and_updates_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/definedness-update-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/definedness-update-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(&reference) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true);
        let name = case["name"].as_str().unwrap();
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if let Some(d) = &result.diagnostic {
            assert_eq!(d.location.source, source);
            assert!(
                d.location.offset + d.location.length <= code.chars().count(),
                "{name}"
            );
        }
        if let (Some(d), Some(location)) =
            (&result.diagnostic, case["expectedLocation"].as_object())
        {
            if d.location.offset != location["offset"].as_u64().unwrap() as usize
                || d.location.length != location["length"].as_u64().unwrap() as usize
            {
                failures.push(format!(
                    "{name}: span ({},{}) expected ({},{})",
                    d.location.offset, d.location.length, location["offset"], location["length"]
                ));
            }
        }
        let expected_error = if case["category"] == "reference-issue" {
            Some(if case["observerOnly"] == true {
                "UnsupportedOperation"
            } else {
                "IndexOutOfBounds"
            })
        } else {
            case["expectedLanguageError"].as_str()
        };
        if let Some(kind) = expected_error {
            if result.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}, got {result:?}"));
            }
        } else if result.diagnostic.is_some()
            || result.value.as_deref() != expected["actual"].as_str()
        {
            failures.push(format!(
                "{name}: expected {}, got {result:?}",
                expected["actual"]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn fallback_catches_a_failure_during_the_second_read() {
    // Expression.IfDefinedOtherwise checks definedness before it reads the value again.
    let mut session = Session::new();
    for (code, expected) in [
        ("int reads=0;", "0"),
        (
            "int unstable(){reads+=1;return reads==1 ? 4 : 1/0;}",
            "int unstable();",
        ),
        ("unstable() ? 9", "9"),
        ("reads", "2"),
        ("reads=0;", "0"),
        ("unstable()?", "true"),
        ("reads", "1"),
    ] {
        let result = session.evaluate("test:///second-read", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
}
#[test]
fn conditional_field_assignment_does_not_evaluate_the_keyword_default() {
    let mut session = Session::new();
    let source = "test:///conditional-field-assignment";
    for code in [
        "int reads = 0;",
        "int defaultValue() { reads += 1; return 7; }",
        "data ConditionalField = conditionalField(int n = defaultValue());",
        "ConditionalField item = conditionalField();",
        "item.n ?= 3;",
        "item.n ?= 4;",
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    let result = session.evaluate(source, "<item.n,reads,item.n?>;");
    assert_eq!(result.value.as_deref(), Some("<3,0,true>"), "{result:?}");
}

#[test]
fn function_keyword_definedness_follows_the_original_call() {
    let mut session = Session::new();
    let source = "test:///function-keyword-definedness";
    for code in [
        "bool assignKeyword(int n = 1) { n=3; return n?; }",
        "bool () captureKeyword(int n = 1) = bool () { return n?; };",
        "bool outer(bool n = true) { bool inner(bool n = n?) { return n; } return inner(); }",
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    let result = session.evaluate(
        source,
        "<assignKeyword(),assignKeyword(n=1),captureKeyword()(),captureKeyword(n=1)(),outer(n=true)>;",
    );
    assert_eq!(
        result.value.as_deref(),
        Some("<false,true,false,true,false>"),
        "{result:?}"
    );
}
