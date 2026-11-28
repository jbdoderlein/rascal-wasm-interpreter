use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn imported_constructor_and_source_function_share_a_name() {
    let active = "workspace:///MixedErrors.rsc";
    for directive in ["extend", "import"] {
        let modules = [
            ModuleSource {
                source: active.into(),
                code: format!(
                    r#"module MixedErrors
{directive} OtherErrors;
import Message;
str asMessage() = error("missing", |memory://probe/M.rsc|).msg;
str asText() = error(|memory://probe/M.rsc|, "missing");"#
                ),
            },
            ModuleSource {
                source: "workspace:///OtherErrors.rsc".into(),
                code: "module OtherErrors\nstr error(value src, str msg, value args...) = msg;"
                    .into(),
            },
        ];
        let result = Session::new()
            .evaluate_workspace_with_interrupt(
                "test:///mixed-errors",
                "<asMessage(), asText()>;",
                active,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{directive}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(r#"<"missing","missing">"#));
    }
}

#[test]
fn same_arity_constructor_overloads_follow_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/constructor-overloads/reference-results.json"
    ))
    .unwrap();
    let active = "workspace:///Shell.rsc";
    let modules = [
        ModuleSource {
            source: active.into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///ConstructorCases.rsc".into(),
            code: include_str!("../experiments/constructor-overloads/ConstructorCases.rsc").into(),
        },
    ];
    let mut session = Session::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///constructor-overloads/{name}");
        assert_eq!(case["passed"], true, "{case}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                active,
                &modules,
                &|| false,
            )
            .result;
        if let Some(kind) = case["error"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            assert_eq!(diagnostic.location.source, source, "{name}");
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                case["actual"],
                "{name}"
            );
        }
    }
}
