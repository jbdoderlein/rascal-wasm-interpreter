use rascal_wasm_interpreter::{ModuleSource, Session};

fn sources() -> Vec<ModuleSource> {
    let mut sources = vec![ModuleSource {
        source: "workspace:///Main.rsc".into(),
        code: "module Main".into(),
    }];
    for (name, code) in [
        (
            "KeywordGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/KeywordGrammar.rsc"),
        ),
        (
            "SpaceGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/SpaceGrammar.rsc"),
        ),
        (
            "CommentGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/CommentGrammar.rsc"),
        ),
        (
            "CombinedGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/CombinedGrammar.rsc"),
        ),
        (
            "MultipleLayouts",
            include_str!("../experiments/spacetime-dsls/layout-modules/MultipleLayouts.rsc"),
        ),
        (
            "InheritedGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/InheritedGrammar.rsc"),
        ),
        (
            "ExtendedGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/ExtendedGrammar.rsc"),
        ),
        (
            "ForwardGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/ForwardGrammar.rsc"),
        ),
        (
            "IndirectGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/IndirectGrammar.rsc"),
        ),
        (
            "ManualGrammar",
            include_str!("../experiments/spacetime-dsls/layout-modules/ManualGrammar.rsc"),
        ),
        (
            "OverrideExtended",
            include_str!("../experiments/spacetime-dsls/layout-modules/OverrideExtended.rsc"),
        ),
    ] {
        sources.push(ModuleSource {
            source: format!("workspace:///{name}.rsc"),
            code: code.into(),
        });
    }
    sources
}

#[test]
fn modular_layouts_match_pinned_jvm() {
    let sources = sources();
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/spacetime-dsls/layout-cases.json"
    ))
    .unwrap();
    let mut session = Session::new();
    for case in cases.as_array().unwrap() {
        if case["freshSession"].as_bool().unwrap_or(false) {
            session = Session::new();
        }
        let command = case["command"].as_str().unwrap();
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///layouts",
                command,
                &sources[0].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{}: {result:?}", case["name"]);
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{}: {command}",
            case["name"]
        );
    }
}

#[test]
fn grammar_errors_keep_original_module_ranges() {
    let mut sources = sources();
    let broken = "module Broken\nimport SpaceGrammar;\nimport CommentGrammar;\n// 😀\nsyntax MissingRule = Unknown;";
    sources.push(ModuleSource {
        source: "workspace:///Broken.rsc".into(),
        code: broken.into(),
    });
    let result = Session::new()
        .evaluate_workspace_with_interrupt(
            "test:///load",
            "import Broken;",
            &sources[0].source,
            &sources,
            &|| false,
        )
        .result;
    let error = result.diagnostic.unwrap();
    let offset = broken[..broken.find("Unknown").unwrap()].chars().count();
    assert_eq!(error.location.source, "workspace:///Broken.rsc");
    assert_eq!(error.location.offset, offset);
    assert_eq!(error.location.length, "Unknown".len());
    assert_eq!(error.location.begin.line, 5);
    assert_eq!(error.location.begin.column, 21);
}

#[test]
fn new_repl_layout_does_not_rewrite_imported_productions() {
    let sources = sources();
    let mut session = Session::new();
    for command in [
        "import CombinedGrammar;",
        "import SpaceGrammar;",
        "import CommentGrammar;",
        "import ParseTree;",
        "layout ReplLayout = [!]* !>> [!];",
        r#"syntax ReplPair = Alpha Beta;"#,
        r#"{ Tree t=parse(#ReplPair,"a b!c#note\nd"); t.prod.symbols[1] == layouts("ReplLayout") && t.args[0].prod.symbols[1] == layouts("Spaces") && t.args[2].prod.symbols[1] == layouts("Comments"); }"#,
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///repl-layout",
                command,
                &sources[0].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        if command.starts_with("{ Tree") {
            assert_eq!(result.value.as_deref(), Some("true"));
        }
    }
}

#[test]
fn local_function_variable_shadows_imported_named_functions() {
    let sources = [
        ModuleSource { source: "workspace:///Main.rsc".into(), code: "module Main".into() },
        ModuleSource { source: "workspace:///Named.rsc".into(), code: "module Named public int align(int n)=n+10; public int use(){ int(int) align=int(int n){return n+1;}; return align(2); }".into() },
    ];
    let mut session = Session::new();
    for (command, expected) in [
        ("import Named;", None),
        ("use();", Some("3")),
        ("int(int) align=int(int n){return n+2;};", None),
        ("align(2);", Some("4")),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///local-callable",
                command,
                &sources[0].source,
                &sources,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{command}: {result:?}");
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(expected));
        }
    }
}

#[test]
fn direct_keyword_difference_rejects_exact_words() {
    let module = rascal_wasm_interpreter::prepare_grammar_module(
        "test:///keywords",
        r#"module Keywords lexical Identifier=[a-z]+;
        keyword Prim="int" | "bool" | "str";
        syntax Reference=Identifier class \ Prim;"#,
    )
    .unwrap();
    for text in ["integer", "boolean", "string"] {
        assert!(module.parse("Reference", "test:///input", text).is_ok());
    }
    for text in ["int", "bool", "str"] {
        assert!(module.parse("Reference", "test:///input", text).is_err());
    }
    let regular = rascal_wasm_interpreter::prepare_grammar_module(
        "test:///regular-keywords",
        "module Regular keyword Prim=[a-z]+;",
    )
    .unwrap();
    assert!(regular
        .parse("Prim", "test:///regular-keyword-input", "abc")
        .is_ok());
}
