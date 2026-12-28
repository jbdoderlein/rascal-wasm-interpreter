use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn positional_patterns_do_not_need_to_disambiguate_keyword_defaults() {
    let modules = [
        ModuleSource {
            source: "workspace:///Shapes.rsc".into(),
            code: "module Shapes data Shape = colored(int v, str color = \"blue\");".into(),
        },
        ModuleSource {
            source: "workspace:///ShapeA.rsc".into(),
            code: "module ShapeA extend Shapes;".into(),
        },
        ModuleSource {
            source: "workspace:///ShapeB.rsc".into(),
            code: "module ShapeB extend Shapes;".into(),
        },
        ModuleSource {
            source: "workspace:///ShapeMain.rsc".into(),
            code: r#"module ShapeMain
import ShapeA;
import ShapeB;
bool positional() { Shape s = ShapeA::colored(7); return colored(int v) := s && v == 7; }"#
                .into(),
        },
    ];
    let result = Session::new()
        .evaluate_workspace_with_interrupt(
            "test:///positional-pattern",
            "positional();",
            &modules[3].source,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn untyped_overloaded_constructor_patterns_match_nodes() {
    let active = "workspace:///PatternMain.rsc";
    let modules = [
        ModuleSource {
            source: "workspace:///PatternSpec.rsc".into(),
            code: "module PatternSpec data Spec = item(str desc);".into(),
        },
        ModuleSource {
            source: "workspace:///PatternValue.rsc".into(),
            code: "module PatternValue data Thing = emptyThing() | item(Thing child);".into(),
        },
        ModuleSource {
            source: active.into(),
            code: r#"module PatternMain
import PatternSpec;
import PatternValue;
bool thingNoMatch() { Thing input = emptyThing(); return item(t) := input; }
bool thingMatch() { Thing input = Thing::item(emptyThing()); return item(t) := input && t == emptyThing(); }
bool specMatch() { Spec input = Spec::item("name"); return item(t) := input && t == "name"; }
data Other = other();
bool unrelated() { Other input = other(); return item(t) := input; }
bool raw() { node input = "item"(0); return item(t) := input && t == 0; }"#
                .into(),
        },
    ];
    let mut session = Session::new();
    for (command, expected) in [
        ("thingNoMatch();", "false"),
        ("thingMatch();", "true"),
        ("specMatch();", "true"),
        ("unrelated();", "false"),
        ("raw();", "true"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///overloaded-node-pattern",
                command,
                active,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        assert_eq!(result.value.as_deref(), Some(expected), "{command}");
    }
}

#[test]
fn map_range_relation_range_and_constructor_overloads_are_visible() {
    let reference = [
        (
            "RangeDecl",
            "module RangeDecl data TestRange = range(int begin, int end);",
        ),
        (
            "RangeBoth",
            r#"module RangeBoth import Map; import Relation; import RangeDecl;
bool both() = range(("x":1,"y":2,"z":1)) == {1,2}
    && range({<1,"a">,<2,"a">}) == {"a"}
    && range({<1,"a",true>}) == {<"a",true>}
    && range(1,2) == RangeDecl::range(1,2);"#,
        ),
        (
            "RangeLocal",
            r#"module RangeLocal import Map; import Relation;
data LocalRange = range(int begin, int end);
rel[loc,loc] empty = {};
bool local() = range(("x":1)) == {1} && range(empty) == {} && range(1,2) is range;"#,
        ),
    ];
    let modules = reference.map(|(name, code)| ModuleSource {
        source: format!("workspace:///{name}.rsc"),
        code: code.into(),
    });
    for (active, code) in [
        (&modules[1].source, "both();"),
        (&modules[2].source, "local();"),
    ] {
        let result = Session::new()
            .evaluate_workspace_with_interrupt(
                "test:///range-overloads",
                code,
                active,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some("true"));
    }
}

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
fn error_of_message_and_error_of_parse_tree_are_alternatives() {
    // Rascal 0.43.2 prints these values. `ParseTree` has `error(Symbol, Production, int)`.
    let active = "workspace:///Errors.rsc";
    for imports in [
        "import Message;\nimport ParseTree;",
        "import ParseTree;\nimport Message;",
    ] {
        let modules = [ModuleSource {
            source: active.into(),
            code: format!(
                r#"module Errors
{imports}
set[Message] found(bool b) = {{error("bad", |a:///|) | b}};
value wrong() {{ try {{ return error("bad", 3); }} catch e: return e; }}
value results() = <found(true), error(str m, _) := error("bad", |a:///|) ? m : "",
  error(sort("A"), prod(sort("A"), [], {{}}), 1), wrong()>;"#
            ),
        }];
        let result = Session::new()
            .evaluate_workspace_with_interrupt("test:///", "results();", active, &modules, &|| {
                false
            })
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(
            result.value.as_deref(),
            Some(
                r#"<{error("bad",|a:///|)},"bad",error(sort("A"),prod(sort("A"),[],{}),1),CallFailed(["bad",3])>"#
            )
        );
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
