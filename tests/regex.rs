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

#[test]
fn extended_regex_restores_captures_and_checks_adjacent_text() {
    let mut session = Session::new();
    for (code, expected) in [
        (
            r#"/^<piece:[a-z]+><piece>$/ := "abab" && piece == "ab";"#,
            "true",
        ),
        (r#"/^<piece:[a-z]+><piece>$/ !:= "abac";"#, "true"),
        (
            r#"/(?=a)a(?!b)/ := "ac" && /(?=a)a(?!b)/ !:= "ab";"#,
            "true",
        ),
        (r#"/(?\<=a|bc)d(?\<!ed)/ := "bcd";"#, "true"),
        (r#"/(?\<=a|bc)d(?\<!ed)/ !:= "ed";"#, "true"),
        (r#"/(?\<!a)b/ !:= "ab";"#, "true"),
        (r#"/(?s)^a.c$/ := "a\nc";"#, "true"),
        (
            r#"/<first:(a)>-<second:b>/ := "a-b" && second == "a";"#,
            "true",
        ),
    ] {
        let result = session.evaluate("test:///extended-regex", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
    let source = "test:///extended-regex/unbounded";
    let result = session.evaluate(source, r#"/(?\<=a+)b/ := "ab";"#);
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "UnsupportedOperation");
    assert_eq!(error.location.source, source);
}

#[test]
fn extended_regex_edge_cases_match_the_pinned_jvm() {
    let mut session = Session::new();
    for code in [
        r#"/^(a|ab)\1$/ := "abab";"#,
        r#"/^(a)?b\1$/ !:= "b";"#,
        r#"/a\2/ !:= "a2";"#,
        r#"/^(a)\1$/i := "aA";"#,
        r#"/^(a*)b\1$/ := "b";"#,
        r#"/^(?:a(?=b)|b)+$/ := "abab";"#,
        r#"/(?\<=ab)c/ !:= "ac";"#,
        r#"/(?\<=^a)b/ !:= "zab";"#,
        r#"/(?\<=🌈)x/ := "🌈x";"#,
    ] {
        let result = session.evaluate("test:///extended-regex/edges", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }
}

#[test]
fn extended_regex_errors_keep_the_pattern_range() {
    let mut session = Session::new();
    let source = "test:///extended-regex/range";
    for pattern in ["/(?=(a))a/", "/(?=(?=a)a)a/", "/(?\\<=a+)b/"] {
        let result = session.evaluate(source, &format!(r#"{pattern} := "ab";"#));
        let diagnostic = result.diagnostic.unwrap();
        assert_eq!(diagnostic.kind, "UnsupportedOperation", "{pattern}");
        assert_eq!(diagnostic.location.source, source);
        assert_eq!(diagnostic.location.offset, 0);
        assert_eq!(
            diagnostic.location.length,
            pattern.chars().count(),
            "{pattern}"
        );
    }
}
