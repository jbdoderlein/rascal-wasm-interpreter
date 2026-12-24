use rascal_wasm_interpreter::Session;

#[test]
fn location_ordering_uses_the_declared_left_operand() {
    let mut session = Session::new();
    let source = "test:///location-order";
    for code in [
        "value a = |memory:///a|;",
        "value b = |memory:///b|;",
        "loc x = |memory:///a|;",
        "loc y = |memory:///b|;",
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    let result = session.evaluate(source, "<a<=b,a<=y,x<=b,b>=a,y>=a,b>=x>;");
    assert_eq!(
        result.value.as_deref(),
        Some("<true,true,false,true,true,false>"),
        "{result:?}"
    );
    for code in ["x < b;", "a > y;"] {
        let error = session.evaluate(source, code).diagnostic.unwrap();
        assert_eq!(error.kind, "UnsupportedOperation");
    }
}

#[test]
fn disjunction_after_a_list_is_not_a_location() {
    let mut session = Session::new();
    let source = "test:///location-disjunction";
    for code in ["import String;", "str s = \"abc\";"] {
        assert!(session.evaluate(source, code).diagnostic.is_none());
    }
    let result = session.evaluate(source, "[] != [size(s)]\n || (false);");
    assert_eq!(result.value.as_deref(), Some("true"), "{result:?}");
    let result = session.evaluate(source, "||;");
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedSyntax");
}

#[test]
fn extension_uses_the_last_nonempty_path_segment() {
    let mut session = Session::new();
    for (command, expected) in [
        (r#"|file:///a.txt/b.noot/|.extension"#, r#""noot""#),
        (r#"|file:///a.txt/b/|.extension"#, r#""""#),
        (
            r#"|file:///a.txt/b.noot/|[extension="aap"]"#,
            "|file:///a.txt/b.aap/|",
        ),
        (
            r#"|file:///a/b.noot/|[extension=".aap"]"#,
            "|file:///a/b.aap/|",
        ),
        (r#"|file:///a/b.noot/|[extension=""]"#, "|file:///a/b/|"),
        (r#"|file:///|[extension=".aap"]"#, "|file:///|"),
    ] {
        let result = session.evaluate("test:///location-extension", command);
        assert_eq!(result.value.as_deref(), Some(expected), "{result:?}");
    }
}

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

#[test]
fn server_authority_updates_preserve_other_components() {
    let mut session = Session::new();
    for (code, expected) in [
        (
            r#"|http://User@a.example:8080/a?q#f|(1,2)[host="B.EXAMPLE"];"#,
            "|http://User@b.example:8080/a?q#f|(1,2)",
        ),
        (
            r#"|https://old@[::1]:443/a|[user="New Name"];"#,
            "|https://New%20Name@[::1]:443/a|",
        ),
        (
            r#"|https://old@[::1]:443/a|[port=-1];"#,
            "|https://old@[::1]/a|",
        ),
        (r#"|project://unknown/some/path|.ls?;"#, "false"),
    ] {
        let result = session.evaluate("test:///server-authority", code);
        assert_eq!(
            result.value.as_deref(),
            Some(expected),
            "{code}: {result:?}"
        );
    }
    session.evaluate("test:///server-authority", "import Exception;");
    let result = session.evaluate(
        "test:///server-authority",
        "(str(){ try { |home:://opaque|; } catch MalFormedURI(str uri): return uri; return \"\"; })();",
    );
    assert_eq!(
        result.value.as_deref(),
        Some(
            r#""home:://opaque:Opaque URI schemes are not supported; the scheme-specific part must start with a / character.""#
        ),
        "{result:?}"
    );
}
