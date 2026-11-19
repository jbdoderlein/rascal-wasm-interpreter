use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn text_values_match_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/value-io/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/value-io/results.json")).unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [
        ModuleSource {
            source: "test:///Main.rsc".into(),
            code: "module Main".into(),
        },
        ModuleSource {
            source: "test:///ValueProbe.rsc".into(),
            code: include_str!("../experiments/value-io/modules/ValueProbe.rsc").into(),
        },
    ];
    let mut session = Session::new();
    let mut failures = vec![];
    for (case, reference) in cases.iter().zip(&reference) {
        assert_eq!(case["command"], reference["command"]);
        assert_eq!(reference["passed"], true, "{reference}");
        if case["freshSession"] == true {
            session.reset();
        }
        let code = case["command"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///value-io",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!("{}: {result:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn parsed_constructor_defaults_retain_their_module_scope() {
    let source = "test:///Codec.rsc";
    let mut modules = [ModuleSource {
        source: source.into(),
        code: r#"module Codec import ValueIO;
data Entry = entry(int number, int label=3);
Entry decode(str s)=readTextValueString(#Entry,s);
"#
        .into(),
    }];
    let mut session = Session::new();
    for command in ["Entry saved=decode(\"entry(7)\");", "saved.label==3;"] {
        let r = session
            .evaluate_workspace_with_interrupt(
                "test:///defaults",
                command,
                source,
                &modules,
                &|| false,
            )
            .result;
        assert!(r.diagnostic.is_none(), "{r:?}");
    }
    modules[0].code = modules[0].code.replace("label=3", "label=4");
    let r = session
        .evaluate_workspace_with_interrupt(
            "test:///defaults",
            "saved.label==3 && decode(\"entry(1)\").label==4;",
            source,
            &modules,
            &|| false,
        )
        .result;
    assert!(r.diagnostic.is_none(), "{r:?}");
    assert_eq!(r.value.as_deref(), Some("true"));
    assert_eq!(
        session
            .evaluate("test:///private", "readTextValueString(\"1\");")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn value_io_import_reset_and_unsupported_file_operations_are_explicit() {
    let mut session = Session::new();
    for code in ["import ValueIO;", "int retained=9;"] {
        let result = session.evaluate("test:///value-io", code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    for code in [
        "getFileLength(|memory:///file|);",
        "readBinaryValueFile(#value,|memory:///file|);",
        "writeTextValueFile(|memory:///file|,1);",
    ] {
        let diagnostic = session
            .evaluate("test:///value-io", code)
            .diagnostic
            .unwrap();
        assert_eq!(diagnostic.kind, "UnsupportedOperation");
        assert_eq!(diagnostic.location.source, "test:///value-io");
        assert!(diagnostic.location.offset + diagnostic.location.length <= code.chars().count());
    }
    assert_eq!(
        session
            .evaluate("test:///value-io", "retained;")
            .value
            .as_deref(),
        Some("9")
    );
    session.reset();
    assert_eq!(
        session
            .evaluate("test:///value-io", "readTextValueString(\"1\");")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn changed_constructor_schemas_are_rejected_before_field_access() {
    let source = "test:///Codec.rsc";
    let mut modules=[ModuleSource {source:source.into(),code:"module Codec import ValueIO; data Entry=entry(int number); value decode(type[Entry] t)=readTextValueString(t,\"entry(1)\");".into()}];
    let mut session = Session::new();
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///schema",
            "type[Entry] oldType=#Entry;",
            source,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    modules[0].code = modules[0].code.replace("int number", "int changed");
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///schema",
            "decode(oldType);",
            source,
            &modules,
            &|| false,
        )
        .result;
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
}
