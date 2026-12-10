use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn current_type_values_match_the_pinned_jvm() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/module-reification-cases.json"
    ))
    .unwrap();
    let results: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/module-reification-results.json"
    ))
    .unwrap();
    let modules = [ModuleSource {
        source: "workspace:///Types.rsc".into(),
        code: include_str!("../experiments/reference/modules/deps/Types.rsc").into(),
    }];
    let mut session = Session::new();
    let mut selected = false;
    let mut checked = 0;
    for (case, reference) in cases.iter().zip(results.iter()) {
        let name = case["name"].as_str().unwrap();
        if name == "mr-types-import" {
            selected = true;
        }
        if name == "mr-salix-import" {
            break;
        }
        if !selected {
            continue;
        }
        if [
            "mr-primitive-real",
            "mr-primitive-loc",
            "mr-primitive-datetime",
            "mr-rel",
            "mr-lrel",
        ]
        .contains(&name)
        {
            continue;
        }
        assert_eq!(reference["passed"], true, "{name}");
        let command = if name == "mr-types-import" {
            ""
        } else {
            case["command"].as_str().unwrap()
        };
        let actual = session
            .evaluate_workspace_with_interrupt(
                "test:///reification",
                command,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = reference["error"].as_str() {
            let expected = if kind == "Throw" { "MultipleKey" } else { kind };
            assert_eq!(
                actual.diagnostic.as_ref().map(|d| d.kind.as_str()),
                Some(expected),
                "{name}: {actual:?}"
            );
        } else {
            assert!(actual.diagnostic.is_none(), "{name}: {actual:?}");
            let expected = reference["actual"].as_str().unwrap();
            assert_eq!(
                actual.value.as_deref().unwrap_or("void"),
                expected,
                "{name}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 36);
}

#[test]
fn generic_reified_parameters_and_shared_message_extensions() {
    let mut session = Session::new();
    for command in [
        "data Msg=inc()|dec();",
        "alias Numbers=list[int];",
        "&T witness(type[&T] t,&T x)=x;",
        "type[list[int]] t=#Numbers;",
    ] {
        let r = session.evaluate("test:///reification", command);
        assert!(r.diagnostic.is_none(), "{r:?}");
    }
    for command in [
        "witness(#int,3)==3;",
        "t==#list[int];",
        "#Msg(str).definitions==#Msg.definitions;",
        "type(#Msg.symbol,#Msg.definitions)==#Msg;",
        "#Msg!=#Msg(str);",
        "#int(tuple[void])==#void;",
        "#int(list[void])!=#void;",
    ] {
        let result = session.evaluate("test:///reification", command);
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some("true"));
    }
}

#[test]
fn labeled_map_type_values_match_the_pinned_jvm() {
    let reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/reification-map-labels-results.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in reference {
        assert_eq!(case["passed"], true);
        let result = session.evaluate(
            "test:///labeled-map-types",
            case["command"].as_str().unwrap(),
        );
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["actual"].as_str().unwrap()
        );
    }
}

#[test]
fn built_in_schema_extensions_remain_local_to_the_session_and_reset() {
    let mut first = Session::new();
    for code in [
        "import Type;",
        "data Symbol=localSymbol();",
        "localSymbol();",
    ] {
        let result = first.evaluate("test:///schema-isolation", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    let mut second = Session::new();
    assert!(second
        .evaluate("test:///schema-isolation", "import Type;")
        .diagnostic
        .is_none());
    let error = second
        .evaluate("test:///schema-isolation", "localSymbol();")
        .diagnostic
        .unwrap();
    assert_eq!(error.kind, "UndeclaredVariable");
    assert_eq!(error.location.source, "test:///schema-isolation");
    first.reset();
    assert!(first
        .evaluate("test:///schema-isolation", "import Type;")
        .diagnostic
        .is_none());
    assert_eq!(
        first
            .evaluate("test:///schema-isolation", "localSymbol();")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}
