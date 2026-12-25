use rascal_wasm_interpreter::{ModuleSource, Session};
#[test]
fn exceptions_follow_the_pinned_reference() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/exceptions/cases.json")).unwrap();
    let suite: serde_json::Value =
        serde_json::from_str(include_str!("../experiments/exceptions/source-checks.json")).unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    assert_eq!(
        modules[0].code,
        include_str!("../experiments/exceptions/modules/ExceptionChecks.rsc")
    );
    let diagnostics: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/exceptions/reference-diagnostics.json"
    ))
    .unwrap();
    let mut session = Session::new();
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let result = session.evaluate_workspace_with_interrupt(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
            suite["active"].as_str().unwrap(),
            &modules,
            &|| false,
        );
        assert!(
            result.module.is_some(),
            "Module load failed: {:?}",
            result.result
        );
        let result = result.result;
        if let Some(reference) = diagnostics.iter().find(|d| d["name"] == case["name"]) {
            if let Some(raw) = reference["location"]
                .as_str()
                .and_then(|s| s.split_once("|(").map(|(_, s)| s))
            {
                let expected: Vec<usize> = raw
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.parse().unwrap())
                    .collect();
                let at = &result.diagnostic.as_ref().expect(name).location;
                let actual = vec![
                    at.offset,
                    at.length,
                    at.begin.line,
                    at.begin.column,
                    at.end.line,
                    at.end.column,
                ];
                assert_eq!(actual, expected, "{name}");
                assert_eq!(
                    at.source,
                    if reference["location"]
                        .as_str()
                        .unwrap()
                        .contains("ExceptionChecks.rsc")
                    {
                        suite["active"].as_str().unwrap().to_owned()
                    } else {
                        format!("test:///repl/{name}")
                    }
                );
            }
        }

        if let Some(error) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            if result.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(error) {
                failures.push(format!("{name}: expected {error}: {result:?}"));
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
fn interruption_is_not_caught_or_replaced_by_finally() {
    use std::cell::Cell;
    for sticky in [true, false] {
        let mut session = Session::new();
        for code in [
            "int counter=0;",
            "int running(){try{while(true){counter+=1;}}catch:return -1;finally{return -2;}}",
        ] {
            assert!(session
                .evaluate("test:///interrupt", code)
                .diagnostic
                .is_none());
        }
        let polls = Cell::new(0usize);
        let result = session.evaluate_with_interrupt("test:///interrupt", "running();", &|| {
            polls.set(polls.get() + 1);
            if sticky {
                polls.get() >= 30_000
            } else {
                polls.get() == 30_000
            }
        });
        assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
        assert_eq!(
            session
                .evaluate("test:///interrupt", "counter>0;")
                .value
                .as_deref(),
            Some("true")
        );
    }
}

#[test]
fn resource_limits_are_not_catchable() {
    let mut session = Session::new();
    assert!(session
        .evaluate(
            "test:///limits",
            "int recurse(int n){try{if(n==0)return 7;return recurse(n-1);}catch:return 1;finally{return 2;}}"
        )
        .diagnostic
        .is_none());
    let within_limit = session.evaluate("test:///limits", "recurse(48);");
    assert!(within_limit.diagnostic.is_none(), "{within_limit:?}");
    assert_eq!(within_limit.value.as_deref(), Some("2"));
    let result = session.evaluate("test:///limits", "recurse(3000);");
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    assert_eq!(
        session.evaluate("test:///limits", "2+3;").value.as_deref(),
        Some("5")
    );
}

#[test]
fn incomplete_native_exception_definitions_are_explicitly_unsupported() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///exceptions", "import Exception;")
        .diagnostic
        .is_none());
    assert_eq!(
        session
            .evaluate("test:///exceptions", "#RuntimeException;")
            .diagnostic
            .unwrap()
            .kind,
        "UnsupportedOperation"
    );
    assert!(session
        .evaluate("test:///exceptions", "import Type;")
        .diagnostic
        .is_none());
    assert!(session
        .evaluate("test:///exceptions", r#"typeOf(IO("example"));"#)
        .diagnostic
        .is_none());
}
