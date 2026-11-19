use rascal_wasm_interpreter::Session;

#[test]
fn strings_and_generators_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/string-generator-cases.json"
    ))
    .unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/string-generator-results.json"
    ))
    .unwrap();

    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for case in &cases {
        let expected = reference
            .iter()
            .find(|r| r["name"] == case["name"])
            .unwrap();
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true);
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["name"], expected["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = session.evaluate(&source, code);
        if case["category"] == "reference-issue" {
            assert_eq!(
                result.diagnostic.as_ref().unwrap().kind,
                "NonVoidTypeRequired"
            );
            continue;
        }
        if let Some(diagnostic) = &result.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count()
            );
            if matches!(
                name,
                "sg-template-scope"
                    | "sg-comp-scope-cleanup"
                    | "sg-quant-all-scope"
                    | "sg-reducer-guard-it-missing"
                    | "sg-reducer-scope-cleanup"
                    | "sg-template-condition-error"
                    | "sg-interpolation-bounds-error"
            ) {
                let raw = expected["errorLocation"]
                    .as_str()
                    .unwrap()
                    .split_once("|(")
                    .unwrap()
                    .1;
                let mut numbers = raw.split(',');
                assert_eq!(
                    diagnostic.location.offset,
                    numbers.next().unwrap().parse::<usize>().unwrap(),
                    "{name}"
                );
                assert_eq!(
                    diagnostic.location.length,
                    numbers.next().unwrap().parse::<usize>().unwrap(),
                    "{name}"
                );
            }
        }
        let expected_value = expected["actual"].as_str();
        let actual_error = result.diagnostic.as_ref().map(|d| d.kind.as_str());
        if let Some(error) = case["expectedError"].as_str() {
            let error = if error == "Throw" {
                expected["exceptionKind"].as_str().unwrap()
            } else {
                error
            };
            if actual_error != Some(error) {
                failures.push(format!("{name}: want {error}, got {result:?}"));
            }
        } else if actual_error.is_some() || result.value.as_deref() != expected_value {
            failures.push(format!("{name}: want {expected_value:?}, got {result:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn generator_closures_keep_their_reference_scopes_between_commands() {
    let mut session = Session::new();
    for (code, expected) in [
        (
            "shared=[int(){return x;} | int x <- [1,2,3]];",
            "[int ();,int ();,int ();]",
        ),
        ("[f() | f <- shared]", "[3,3,3]"),
        (
            "separate=([] | it+[int(){return x;}] | int x <- [1,2,3]);",
            "[int ();,int ();,int ();]",
        ),
        ("[f() | f <- separate]", "[1,2,3]"),
        ("shared[0]()", "3"),
        ("separate[0]()", "1"),
    ] {
        let result = session.evaluate("test:///captures", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
}
