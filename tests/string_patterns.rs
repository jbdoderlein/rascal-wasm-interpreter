use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn interpolated_patterns_follow_the_pinned_reference() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/string-patterns/cases.json")).unwrap();
    let diagnostics: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/string-patterns/reference-diagnostics.json"
    ))
    .unwrap();
    let mut failures = Vec::new();
    let suite: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/string-patterns/source-checks.json"
    ))
    .unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    assert_eq!(
        modules[0].code,
        include_str!("../experiments/string-patterns/modules/StringRoutes.rsc")
    );
    let mut session = Session::new();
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
        if let Some(diagnostic) = &result.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length
                    <= case["command"].as_str().unwrap().chars().count()
            );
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
        }
        let expected = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str());
        if result.diagnostic.as_ref().map(|d| d.kind.as_str()) != expected
            || (expected.is_none()
                && result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap())
        {
            failures.push(format!(
                "{name}: expected {:?} {}: {result:?}",
                expected, case["expected"]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn interrupted_pattern_templates_preserve_session_writes() {
    use std::cell::Cell;
    for sticky in [true, false] {
        let mut session = Session::new();
        for code in [
            "int progress=0;",
            r#"bool waiting(){return "<while(true){progress+=1;>x<}>" := "";}"#,
        ] {
            let result = session.evaluate("test:///string-pattern-interrupt", code);
            assert!(result.diagnostic.is_none(), "{result:?}");
        }
        let polls = Cell::new(0);
        let result = session.evaluate_with_interrupt(
            "test:///string-pattern-interrupt",
            "waiting();",
            &|| {
                polls.set(polls.get() + 1);
                if sticky {
                    polls.get() >= 30000
                } else {
                    polls.get() == 30000
                }
            },
        );
        assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
        assert_eq!(
            session
                .evaluate("test:///string-pattern-interrupt", "progress>0;")
                .value
                .as_deref(),
            Some("true")
        );
        assert_eq!(
            session
                .evaluate("test:///string-pattern-interrupt", "2+3;")
                .value
                .as_deref(),
            Some("5")
        );
    }
}
