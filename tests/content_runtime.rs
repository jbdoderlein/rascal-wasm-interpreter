use rascal_wasm_interpreter::{ModuleSource, Session};
#[test]
fn content_values_and_callbacks_follow_the_pinned_reference() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/content-runtime/cases.json")).unwrap();
    let diagnostics: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/content-runtime/reference-diagnostics.json"
    ))
    .unwrap();
    let modules = vec![ModuleSource {
        source: "test:///ContentRuntimeFixture.rsc".into(),
        code: include_str!("../experiments/content-runtime/modules/ContentRuntimeFixture.rsc")
            .replace("extend Content;", "import Content;"),
    }];
    let mut session = Session::new();
    let mut failures = Vec::new();
    for case in cases {
        if case["freshSession"] == true {
            session.reset();
        }
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        let reference = diagnostics.iter().find(|d| d["name"] == case["name"]);
        let expected = case["nativeError"].as_str().or_else(|| {
            case["expectedError"].as_str().map(|e| {
                if e == "Throw" {
                    if name.starts_with("view-normal") {
                        "CallFailed"
                    } else {
                        "NoSuchField"
                    }
                } else {
                    e
                }
            })
        });
        if result.diagnostic.as_ref().map(|d| d.kind.as_str()) != expected
            || (expected.is_none()
                && result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap())
        {
            failures.push(format!(
                "{name}: expected {expected:?} {}: {result:?}",
                case["expected"]
            ));
        }
        if let Some(d) = &result.diagnostic {
            assert!(d.location.length > 0, "{name}: {d:?}");
            if d.location.source != source {
                failures.push(format!("{name}: unexpected source: {d:?}"));
            }
            if let Some(raw) = reference
                .and_then(|r| r["location"].as_str())
                .and_then(|s| s.split_once("|(").map(|(_, s)| s))
            {
                let expected: Vec<usize> = raw
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.parse().unwrap())
                    .collect();
                let at = &d.location;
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
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn original_counter_request_cycle() {
    let suite: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/content-runtime/counter-source.json"
    ))
    .unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    let mut session = Session::new();
    let polls = std::cell::Cell::new(0usize);
    let result = session.evaluate_workspace_with_interrupt(
        "test:///content-counter",
        "cycle();",
        suite["active"].as_str().unwrap(),
        &modules,
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 30_000_000
        },
    );
    assert!(
        result.result.diagnostic.is_none(),
        "{result:?}, polls={}",
        polls.get()
    );
    assert_eq!(result.result.value.as_deref(), Some("true"));
    polls.set(0);
    let content = session.evaluate_workspace_with_interrupt(
        "test:///content-counter",
        "contentRoundtrip();",
        suite["active"].as_str().unwrap(),
        &modules,
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 30_000_000
        },
    );
    assert!(content.result.diagnostic.is_none(), "{content:?}");
    assert_eq!(content.result.value.as_deref(), Some("true"));
}

#[test]
fn retained_content_callbacks_keep_their_module_after_reload() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///content-retain", "import Content;")
        .diagnostic
        .is_none());
    let source = "test:///ContentAdapter.rsc";
    let original="module ContentAdapter\nimport Content;\nint count=0;\nContent make()=content(\"counter\",Response(Request r){count+=1;return plain(\"<count>:<r.path>\");});";
    let mut modules = vec![ModuleSource {
        source: source.into(),
        code: original.into(),
    }];
    for (code, expected) in [
        ("Content saved=make();", None),
        ("saved.callback(get(\"/old\")).content;", Some("\"1:/old\"")),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///content-retain",
                code,
                source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(expected));
        }
    }
    modules[0].code = original.replace("count=0", "count=100");
    for (code, expected) in [
        ("saved.callback(get(\"/old\")).content;", "\"2:/old\""),
        ("make().callback(get(\"/new\")).content;", "\"101:/new\""),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///content-retain",
                code,
                source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}

#[test]
fn interrupted_content_callbacks_keep_writes_without_a_browser_display() {
    use std::cell::Cell;
    for sticky in [true, false] {
        let mut session = Session::new();
        for code in [
            "import Content;",
            "int count=0;",
            r#"Content busy=content("busy",Response(Request r){count+=1;while(true){count+=0;}return plain("");});"#,
        ] {
            let result = session.evaluate("test:///content-stop", code);
            assert!(result.diagnostic.is_none(), "{result:?}");
            assert!(result.display.is_none());
        }
        let polls = Cell::new(0usize);
        let result = session.evaluate_with_interrupt(
            "test:///content-stop",
            "busy.callback(get(\"/\"));",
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
                .evaluate("test:///content-stop", "count;")
                .value
                .as_deref(),
            Some("1")
        );
        assert_eq!(
            session
                .evaluate("test:///content-stop", "2+3;")
                .value
                .as_deref(),
            Some("5")
        );
    }
}

#[test]
fn repl_content_import_survives_module_changes() {
    let mut session = Session::new();
    let source = "test:///Active.rsc";
    for (module, commands) in [
        ("module Active import Content;", vec!["import Content;", "get(\"/\");"]),
        ("module Active int n=1;", vec!["import Content;", "get(\"/\");", "content(\"local\",Response(Request r){return plain(r.path);}).callback(get(\"/\")).content;", "content(\"local\",Response(Request r){return plain(r.path);}).title;"]),
    ] {
        let modules = vec![ModuleSource {source:source.into(), code:module.into()}];
        for code in commands {
            let result=session.evaluate_workspace_with_interrupt("test:///repl-content",code,source,&modules,&||false).result;
            assert!(result.diagnostic.is_none(),"{code}: {result:?}");
        }
    }
}

#[test]
fn content_aliases_remain_available_inside_loaded_functions() {
    let mut session = Session::new();
    let source = "test:///ContentAliases.rsc";
    let modules = vec![ModuleSource {
        source: source.into(),
        code: r#"module ContentAliases
import Content;
bool aliases() {
  Body body = value(type[value] t){return 3;};
  ViewColumn column = besideViewColumn();
  return body(#int)==3 && column == -2;
}
"#
        .into(),
    }];
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///content-aliases",
            "aliases();",
            source,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn native_mime_table_updates_are_explicitly_unsupported() {
    let mut session = Session::new();
    let imported = session.evaluate("test:///mime", "import Content;");
    assert!(imported.diagnostic.is_none(), "{imported:?}");
    for code in [
        "mimeTypes[\"txt\"]=\"custom/type\";",
        "mimeTypes+=(\"txt\":\"custom/type\");",
    ] {
        let result = session.evaluate("test:///mime", code);
        let diagnostic = result.diagnostic.unwrap();
        assert_eq!(diagnostic.kind, "UnsupportedOperation");
        assert_eq!(diagnostic.location.source, "test:///mime");
        assert!(diagnostic.location.length > 0);
    }
    let result = session.evaluate("test:///mime", r#"(bool(){map[str,str] mimeTypes=("txt":"local");mimeTypes["txt"]="changed";return mimeTypes["txt"]=="changed" && response(|file:///x.txt|).mimeType=="text/plain";})();"#);
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
    let source = "test:///MimeGlobal.rsc";
    let modules = vec![ModuleSource {
        source: source.into(),
        code: r#"module MimeGlobal
import Content;
void change(){mimeTypes["txt"]="custom/type";}
"#
        .into(),
    }];
    let result = session
        .evaluate_workspace_with_interrupt("test:///mime", "change();", source, &modules, &|| false)
        .result;
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
}
