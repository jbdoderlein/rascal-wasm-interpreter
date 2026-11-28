use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session, WorkspaceEvaluation};

fn sources() -> Vec<ModuleSource> {
    [
        "Helper",
        "Base",
        "App",
        "Left",
        "Right",
        "Diamond",
        "CycleA",
        "CycleB",
        "MixedA",
        "MixedB",
        "Self",
        "GrammarBase",
        "GrammarApp",
        "UseApp",
    ]
    .into_iter()
    .map(|name| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: std::fs::read_to_string(format!("experiments/module-extension/modules/{name}.rsc"))
            .unwrap(),
    })
    .collect()
}
fn run(
    session: &mut Session,
    root: &str,
    code: &str,
    sources: &[ModuleSource],
) -> WorkspaceEvaluation {
    session.evaluate_workspace_with_interrupt(
        "test:///extension-repl",
        code,
        &format!("test:///{root}.rsc"),
        sources,
        &|| false,
    )
}
fn value(result: Evaluation, expected: &str) {
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some(expected));
}
#[test]
fn inherited_functions_use_copied_globals_private_declarations_and_own_dispatch() {
    let mut session = Session::new();
    let sources = sources();
    value(
        run(&mut session, "App", "inherited(3);", &sources).result,
        "19",
    );
    value(run(&mut session, "App", "access();", &sources).result, "7");
    value(
        run(&mut session, "App", "increment();", &sources).result,
        "2",
    );
    let imported = run(&mut session, "App", "import Base;", &sources).result;
    assert!(imported.diagnostic.is_none(), "{imported:?}");
    assert!(imported.value.is_none());
    value(
        run(&mut session, "App", "Base::count;", &sources).result,
        "1",
    );
    value(
        run(&mut session, "App", "Base::inherited(3);", &sources).result,
        "23",
    );
    value(
        run(&mut session, "App", "App::count;", &sources).result,
        "2",
    );
    let hidden = run(&mut session, "App", "secret;", &sources)
        .result
        .diagnostic
        .unwrap();
    assert_eq!(hidden.kind, "UndeclaredVariable");
    assert_eq!(hidden.location.source, "test:///extension-repl");
}
#[test]
fn diamond_rebinds_inherited_calls_and_initializes_dependencies_once() {
    let mut session = Session::new();
    let sources = sources();
    value(
        run(&mut session, "Diamond", "left();", &sources).result,
        "19",
    );
    value(
        run(&mut session, "Diamond", "right();", &sources).result,
        "22",
    );
    value(
        run(&mut session, "Diamond", "increment();", &sources).result,
        "2",
    );
}
#[test]
fn cycles_reject_extension_edges_and_report_the_source() {
    for (root, expected) in [
        ("CycleA", "CyclicExtend"),
        ("MixedB", "CyclicImportExtend"),
        ("Self", "CyclicExtend"),
    ] {
        let mut session = Session::new();
        let result = run(&mut session, root, "", &sources());
        let error = result.result.diagnostic.unwrap();
        assert_eq!(error.kind, expected);
        assert!(error.location.source.starts_with("test:///"));
        assert!(error.location.offset > 0);
        assert!(result.module.is_none());
    }
}
#[test]
fn imported_extension_exports_inherited_types_and_values() {
    let mut session = Session::new();
    let sources = sources();
    value(
        run(&mut session, "UseApp", "identity(4);", &sources).result,
        "4",
    );
    assert!(run(&mut session, "UseApp", "import App;", &sources)
        .result
        .diagnostic
        .is_none());
    value(
        run(&mut session, "UseApp", "inherited(3);", &sources).result,
        "19",
    );
    value(
        run(&mut session, "UseApp", "item(4);", &sources).result,
        "item(4)",
    );
}
#[test]
fn grammar_extension_combines_productions_before_initialization() {
    let mut session = Session::new();
    value(
        run(&mut session, "GrammarApp", "accepts();", &sources()).result,
        "true",
    );
}
#[test]
fn source_replacement_rebuilds_copies_and_preserves_old_function_environments() {
    let mut session = Session::new();
    let mut sources = sources();
    value(
        run(
            &mut session,
            "App",
            "int saved(int n) = inherited(n);",
            &sources,
        )
        .result,
        "int saved(int);",
    );
    value(
        run(&mut session, "App", "increment();", &sources).result,
        "2",
    );
    sources
        .iter_mut()
        .find(|s| s.source == "test:///Base.rsc")
        .unwrap()
        .code = sources
        .iter()
        .find(|s| s.source == "test:///Base.rsc")
        .unwrap()
        .code
        .replace("count = 1", "count = 8");
    let result = run(&mut session, "App", "inherited(3);", &sources);
    assert!(result.module.unwrap().reloaded);
    value(result.result, "26");
    // A REPL function resolves the new module through the retained REPL scope.
    value(run(&mut session, "App", "saved(3);", &sources).result, "26");
}
#[test]
fn datatype_keyword_defaults_use_their_visible_module_scope() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/checker-feasibility/checker-distributed-field.json"
    ))
    .unwrap();
    let cases = &fixture["scopedDefaults"];
    let sources: Vec<ModuleSource> = serde_json::from_value(cases["modules"].clone()).unwrap();
    let active = cases["active"].as_str().unwrap();
    let mut session = Session::new();
    for case in cases["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["passed"], true, "{name}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                active,
                &sources,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["actual"].as_str().unwrap(),
            "{name}"
        );
    }
}
#[test]
fn an_extended_module_import_does_not_replace_a_source_function() {
    let active = "workspace:///LayoutMain.rsc";
    let modules = [
        ModuleSource {
            source: "workspace:///LayoutValue.rsc".into(),
            code: r#"module LayoutValue
data LayoutType = aLayout(str ident);
LayoutType layouts(str name) = aLayout(name);"#
                .into(),
        },
        ModuleSource {
            source: "workspace:///LayoutBridge.rsc".into(),
            code: "module LayoutBridge import ParseTree;".into(),
        },
        ModuleSource {
            source: "workspace:///SchemaVisible.rsc".into(),
            code: "module SchemaVisible extend ParseTree;".into(),
        },
        ModuleSource {
            source: "workspace:///SchemaTwin.rsc".into(),
            code: "module SchemaTwin extend SchemaVisible;".into(),
        },
        ModuleSource {
            source: "workspace:///LayoutDiamond.rsc".into(),
            code: r#"module LayoutDiamond
extend SchemaVisible;
import SchemaTwin;
import LayoutValue;
value diamondObservation() = layouts("D");"#
                .into(),
        },
        ModuleSource {
            source: active.into(),
            code: r#"module LayoutMain
extend LayoutValue;
extend LayoutBridge;
value observed() = layouts("A");"#
                .into(),
        },
    ];
    for (source, command, expected) in [
        (active, "observed();", r#"aLayout("A")"#),
        (
            "workspace:///LayoutDiamond.rsc",
            "diamondObservation();",
            r#"aLayout("D")"#,
        ),
    ] {
        let result = Session::new()
            .evaluate_workspace_with_interrupt(
                "test:///extended-parse-tree-import",
                command,
                source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}
