use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

fn value(session: &mut Session, code: &str, expected: &str) {
    let r = session.evaluate("test:///json", code);
    assert!(r.diagnostic.is_none(), "{code}: {r:?}");
    assert_eq!(r.value.as_deref().unwrap_or("void"), expected, "{code}");
}

#[test]
fn json_bindings_are_local_to_module_imports_and_keep_types_after_reload() {
    let mut session = Session::new();
    let active = "workspace:///FormApp.rsc";
    let mut modules=vec![
        ModuleSource{source:active.into(),code:"module FormApp import FormCodec; int count()=decode(payload()); int named()=readCount(\"[7]\");".into()},
        ModuleSource{source:"workspace:///FormCodec.rsc".into(),code:r#"module FormCodec import lang::json::IO; import Type;
str payload()=asJSON(("count":3));
int decode(str input)=typeCast(#int,parseJSON(#node,input).count);
int readCount(str input)=parseJSON(#tuple[int count],input).count;
"#.into()}
    ];
    for (code, expected) in [
        ("count()==3 && named()==7;", "true"),
        ("int() saved=count;", "int count();"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt("test:///form", code, active, &modules, &|| false)
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
    modules[1].code = modules[1].code.replace(r#"("count":3)"#, r#"("count":4)"#);
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///form",
            "count()==4 && saved()==3;",
            active,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
    assert_eq!(
        session
            .evaluate("test:///form", "asJSON(3);")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn json_limits_interrupt_and_reset_preserve_the_session_rules() {
    let mut session = Session::new();
    value(&mut session, "import lang::json::IO;", "void");
    value(&mut session, "int retained=3;", "3");
    value(&mut session, "str input=\"[]\";", "\"[]\"");
    let polls = Cell::new(0);
    let command = "parseJSON(#list[int],input);";
    let baseline = session.evaluate_with_interrupt("test:///json", command, &|| {
        polls.set(polls.get() + 1);
        false
    });
    assert!(baseline.diagnostic.is_none());
    let before = polls.get();
    let input = format!("[{}]", vec!["1"; 500].join(","));
    value(
        &mut session,
        &format!("input={};", serde_json::to_string(&input).unwrap()),
        &serde_json::to_string(&input).unwrap(),
    );
    polls.set(0);
    let result = session.evaluate_with_interrupt("test:///json", command, &|| {
        polls.set(polls.get() + 1);
        polls.get() > before + 50
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    value(&mut session, "retained;", "3");
    value(
        &mut session,
        "parseJSON(#list[int],\"[1,2]\")==[1,2];",
        "true",
    );
    value(&mut session, "list[int] output=[];", "[]");
    polls.set(0);
    let command = "asJSON(output);";
    let baseline = session.evaluate_with_interrupt("test:///json", command, &|| {
        polls.set(polls.get() + 1);
        false
    });
    assert!(baseline.diagnostic.is_none());
    let before = polls.get();
    let changed = session.evaluate("test:///json", "output=[0..500];");
    assert!(changed.diagnostic.is_none());
    polls.set(0);
    let result = session.evaluate_with_interrupt("test:///json", command, &|| {
        polls.set(polls.get() + 1);
        polls.get() > before + 50
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    value(&mut session, "output[499];", "499");
    let input = format!("{}0{}", "[".repeat(70), "]".repeat(70));
    let command = format!(
        "parseJSON(#value,{});",
        serde_json::to_string(&input).unwrap()
    );
    let result = session.evaluate("test:///json-depth", &command);
    assert_eq!(result.diagnostic.unwrap().kind, "ResourceLimit");
    value(&mut session, "asJSON(3);", "\"3\"");
    session.reset();
    assert_eq!(
        session
            .evaluate("test:///json", "asJSON(3);")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn original_html_source_loading_can_be_interrupted() {
    let mut session = Session::new();
    value(&mut session, "int kept=5;", "5");
    let sources = ["Node", "Core", "HTML"].map(|name| ModuleSource {
        source: format!("workspace:///salix/{name}.rsc"),
        code: std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("libraries/salix/src/salix/{name}.rsc")),
        )
        .unwrap(),
    });
    let polls = Cell::new(0);
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///html",
            "",
            "workspace:///salix/HTML.rsc",
            &sources,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > 50_000
            },
        )
        .result;
    let diagnostic = result.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "Interrupted");
    let input = sources
        .iter()
        .find(|m| m.source == diagnostic.location.source)
        .unwrap();
    assert!(diagnostic.location.offset + diagnostic.location.length <= input.code.chars().count());
    value(&mut session, "kept;", "5");
}

#[test]
fn selected_json_cases_match_the_pinned_reference() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/json-library/cases.json")).unwrap();
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let code = case["command"].as_str().unwrap();
        let result = if let Some(active) = case["workspace"]["active"].as_str() {
            let modules: Vec<ModuleSource> =
                serde_json::from_value(case["workspace"]["modules"].clone()).unwrap();
            session
                .evaluate_workspace_with_interrupt(&source, code, active, &modules, &|| false)
                .result
        } else {
            session.evaluate(&source, code)
        };
        if let Some(error) = case["nativeError"]
            .as_str()
            .or(case["expectedError"].as_str())
        {
            let d = result.diagnostic.expect(name);
            assert_eq!(d.kind, error, "{name}: {d:?}");
            assert_eq!(d.location.source, source, "{name}");
            if let Some(span) = case["nativeSpan"].as_array() {
                assert_eq!(
                    d.location.offset,
                    span[0].as_u64().unwrap() as usize,
                    "{name}"
                );
                assert_eq!(
                    d.location.length,
                    span[1].as_u64().unwrap() as usize,
                    "{name}"
                );
            }
            assert!(
                d.location.offset + d.location.length <= code.chars().count(),
                "{name}"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["expected"].as_str().unwrap(),
                "{name}"
            );
        }
    }
}
