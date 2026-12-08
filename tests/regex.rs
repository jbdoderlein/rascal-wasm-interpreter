use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn named_capture_ignores_whitespace_after_the_colon() {
    let mut session = Session::new();
    for (command, expected) in [
        (
            r#"[c | /\\<c: [\" \' \< \> \\ b f n r t]>/m := "\\n"]"#,
            r#"["n"]"#,
        ),
        (r#"[c | /<c: a >$/ := "a "]"#, r#"["a "]"#),
        (r#"[c | /<c: \ a>$/ := " a"]"#, r#"[" a"]"#),
    ] {
        let result = session.evaluate("test:///named-capture-spacing", command);
        assert_eq!(result.value.as_deref(), Some(expected), "{result:?}");
    }
}

#[test]
fn regex_patterns_follow_the_pinned_reference() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/regex/cases.json")).unwrap();
    let diagnostics: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/regex/reference-diagnostics.json"
    ))
    .unwrap();
    let mut failures = Vec::new();
    let mut session = Session::new();
    let suite: serde_json::Value =
        serde_json::from_str(include_str!("../experiments/regex/source-checks.json")).unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    assert_eq!(
        modules[0].code,
        include_str!("../experiments/regex/modules/RegexRoutes.rsc")
    );
    for case in cases {
        if case["freshSession"] == true {
            session.reset();
        }
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let result = if case["category"] == "module" {
            session
                .evaluate_workspace_with_interrupt(
                    &source,
                    case["command"].as_str().unwrap(),
                    suite["active"].as_str().unwrap(),
                    &modules,
                    &|| false,
                )
                .result
        } else {
            session.evaluate(&source, case["command"].as_str().unwrap())
        };
        let expected_error = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str());
        let actual_error = result.diagnostic.as_ref().map(|d| d.kind.as_str());
        if actual_error != expected_error
            || (expected_error.is_none()
                && result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap())
        {
            failures.push(format!(
                "{name}: expected {:?} {}: {result:?}",
                expected_error, case["expected"]
            ));
        }
        if let Some(diagnostic) = &result.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            if let Some(raw) = diagnostics
                .iter()
                .find(|d| d["name"] == case["name"])
                .and_then(|d| d["location"].as_str())
                .and_then(|s| s.split_once("|(").map(|(_, s)| s))
            {
                let expected: Vec<usize> = raw
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.parse().unwrap())
                    .collect();
                let at = &diagnostic.location;
                assert_eq!(
                    vec![
                        at.offset,
                        at.length,
                        at.begin.line,
                        at.begin.column,
                        at.end.line,
                        at.end.column
                    ],
                    expected,
                    "{name}"
                );
            }

            assert!(
                diagnostic.location.offset + diagnostic.location.length
                    <= case["command"].as_str().unwrap().chars().count()
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn regex_limits_and_interruption_preserve_the_session() {
    use std::cell::Cell;
    let mut session = Session::new();
    for code in [
        r#"str subject="<for(_ <- [0..100000]) {>a<}>";"#,
        "int completed=0;",
        "bool search(){completed+=1;try{return /a+b/ := subject;}catch:return true;finally{return false;}}",
    ] {
        let result=session.evaluate("test:///regex-limits",code);
        assert!(result.diagnostic.is_none(),"{result:?}");
    }
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///regex-limits", "search();", &|| {
        polls.set(polls.get() + 1);
        false
    });
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    let stop_at = polls.get() - 100;
    polls.set(0);
    let result = session.evaluate_with_interrupt("test:///regex-limits", "search();", &|| {
        polls.set(polls.get() + 1);
        polls.get() == stop_at
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    for code in [
        r#"/a{1000000}/ := "";"#.to_owned(),
        r#"/<subject>/ := "";"#.to_owned(),
        format!("/{}/ := \"\";", "a".repeat(4097)),
    ] {
        assert_eq!(
            session
                .evaluate("test:///regex-limits", &code)
                .diagnostic
                .unwrap()
                .kind,
            "ResourceLimit"
        );
    }
    assert_eq!(
        session
            .evaluate("test:///regex-limits", "completed;")
            .value
            .as_deref(),
        Some("2")
    );
    assert_eq!(
        session
            .evaluate("test:///regex-limits", "2+3;")
            .value
            .as_deref(),
        Some("5")
    );
}

#[test]
fn captured_regex_values_survive_collection_between_commands() {
    let mut session = Session::new();
    for code in [
        r#"str() make(){if(/<word:[a-z]+>/ := "word"){return str(){return word;};}return str(){return "miss";};}"#,
        "str() saved=make();",
        "int unrelated=1;",
    ] {
        let result = session.evaluate("test:///regex-capture", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    assert_eq!(
        session
            .evaluate("test:///regex-capture", "saved();")
            .value
            .as_deref(),
        Some("\"word\"")
    );
}
