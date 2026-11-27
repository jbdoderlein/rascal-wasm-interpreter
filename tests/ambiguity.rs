//! Parse forests, ambiguity clusters, and Ambiguity exceptions.
//! The JVM observations are in experiments/ambiguity.
use rascal_wasm_interpreter::{ModuleSource, Session};

fn modules() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///AmbCases.rsc".into(),
            code: include_str!("../experiments/ambiguity/AmbCases.rsc").into(),
        },
    ]
}

fn run(session: &mut Session, modules: &[ModuleSource], name: &str, command: &str) -> String {
    let result = session
        .evaluate_workspace_with_interrupt(
            &format!("test:///repl/{name}"),
            command,
            &modules[0].source,
            modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{name}: {result:?}");
    result.value.unwrap_or_else(|| "void".into())
}

#[test]
fn ambiguity_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/ambiguity/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/ambiguity/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    let modules = modules();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true, "{observed}");
        let name = case["name"].as_str().unwrap();
        let actual = run(
            &mut session,
            &modules,
            name,
            case["command"].as_str().unwrap(),
        );
        assert_eq!(actual, case["expected"].as_str().unwrap(), "{name}");
    }
}

#[test]
fn unsupported_parse_options_fail_explicitly() {
    let mut session = Session::new();
    let modules = modules();
    run(&mut session, &modules, "import", "import AmbCases;");
    run(&mut session, &modules, "import-tree", "import ParseTree;");
    for (command, kind) in [
        (
            "parse(#E, \"1\", allowRecovery=true);",
            "UnsupportedOperation",
        ),
        (
            "parse(#E, \"1\", filters={Tree(Tree t) { return t; }});",
            "UnsupportedOperation",
        ),
        ("parse(#E, \"1\", allowAmbiguity=1);", "CallFailed"),
        (
            "parse(#E, \"1\", unknown=true);",
            "UndeclaredKeywordParameter",
        ),
        ("parser(#E, allowAmbiguity=true);", "UnsupportedOperation"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///repl/options",
                command,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert_eq!(
            result.diagnostic.map(|d| d.kind).as_deref(),
            Some(kind),
            "{command}"
        );
    }
}

#[test]
fn forest_conversion_is_interruptible_and_keeps_the_session() {
    use std::cell::Cell;
    let mut session = Session::new();
    let modules = modules();
    run(&mut session, &modules, "import", "import AmbCases;");
    run(&mut session, &modules, "import-tree", "import ParseTree;");
    let command = "depth(parse(#E, \"1-2-3-4-5-6-7\", allowAmbiguity=true, maxAmbDepth=-1));";
    let polls = Cell::new(0);
    let stopped = session.evaluate_workspace_with_interrupt(
        "test:///repl/stop",
        command,
        &modules[0].source,
        &modules,
        &|| {
            polls.set(polls.get() + 1);
            polls.get() >= 2000
        },
    );
    assert_eq!(stopped.result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(run(&mut session, &modules, "again", command), "5");
}
