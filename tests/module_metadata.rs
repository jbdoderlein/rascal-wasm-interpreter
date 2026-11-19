use rascal_wasm_interpreter::{ModuleSource, Session};

fn sources(model: &str) -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Main.rsc".into(),
            code: "module Main import Model; str describe()=Model::describe(); value signature()=Model::signature();".into(),
        },
        ModuleSource { source: "workspace:///Model.rsc".into(), code: model.into() },
    ]
}
fn check(session: &mut Session, modules: &[ModuleSource], code: &str, expected: &str) {
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///metadata",
            code,
            "workspace:///Main.rsc",
            modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(result.value.as_deref(), Some(expected), "{code}");
}

#[test]
fn retained_calls_keep_aliases_and_constructor_defaults_after_reload() {
    let old = sources(
        r#"module Model
private alias Element=int;
data Item(str origin="old")=item(Element x);
str describe(){Item x=item(1);return "<x.x>:<x.origin>";}
value signature()=#Element;
"#,
    );
    let new = sources(
        r#"module Model
private alias Element=str;
data Item(str origin="new")=item(Element x);
str describe(){Item x=item("text");return "<x.x>:<x.origin>";}
value signature()=#Element;
"#,
    );
    let mut session = Session::new();
    check(&mut session, &old, "retained=describe;", "str describe();");
    check(
        &mut session,
        &old,
        "retainedType=signature;",
        "value signature();",
    );
    check(&mut session, &new, "describe();", "\"text:new\"");
    check(&mut session, &new, "retained();", "\"1:old\"");
    check(
        &mut session,
        &new,
        "retainedType()==#int && signature()==#str;",
        "true",
    );
    let mut invalid = new.clone();
    invalid[1].code = invalid[1].code.replace("Element=str", "Element=bool");
    invalid[1].code.push_str("str invalid=describe();");
    let failed = session
        .evaluate_workspace_with_interrupt(
            "test:///metadata",
            "retained=describe;",
            "workspace:///Main.rsc",
            &invalid,
            &|| false,
        )
        .result;
    let diagnostic = failed
        .diagnostic
        .expect("The incompatible constructor must fail.");
    assert_eq!(diagnostic.kind, "CallFailed");
    assert_eq!(diagnostic.location.source, "workspace:///Model.rsc");
    assert!(
        diagnostic.location.offset + diagnostic.location.length <= invalid[1].code.chars().count()
    );
    check(
        &mut session,
        &new,
        "retained()==\"1:old\" && describe()==\"text:new\";",
        "true",
    );
    check(
        &mut session,
        &new,
        "retainedType()==#int && signature()==#str;",
        "true",
    );
}
