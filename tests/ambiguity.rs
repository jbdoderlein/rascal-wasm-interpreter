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
fn visit_reuses_rewritten_ambiguities_within_one_visit() {
    let mut session = Session::new();
    let modules = modules();
    let rewrite =
        "visit ([first, second]) { case char(int _) => { hits += 1; char(100 + hits); } }";
    for (name, code) in [
        ("import-tree", "import ParseTree;"),
        ("first", "Tree first = amb({char(97), char(98)});"),
        ("second", "Tree second = amb({char(98), char(97)});"),
        ("hits", "int hits = 0;"),
    ] {
        run(&mut session, &modules, name, code);
    }
    run(
        &mut session,
        &modules,
        "rewrite",
        &format!("list[Tree] changed = {rewrite};"),
    );
    assert_eq!(
        run(
            &mut session,
            &modules,
            "shared-result",
            "<hits, changed[0] == changed[1], changed[0] == amb({char(101), char(102)})>;",
        ),
        "<2,true,true>"
    );
    run(
        &mut session,
        &modules,
        "rewrite-again",
        &format!("list[Tree] changedAgain = {rewrite};"),
    );
    assert_eq!(run(&mut session, &modules, "fresh-visit", "hits;"), "4");
}

#[test]
fn unsupported_parse_options_fail_explicitly() {
    let mut session = Session::new();
    let modules = modules();
    run(&mut session, &modules, "import", "import AmbCases;");
    run(&mut session, &modules, "import-tree", "import ParseTree;");
    for (command, kind) in [
        ("parse(#E, \"!\", allowRecovery=true);", "ParseError"),
        (
            "parse(#E, \"1\", filters={Tree(Tree t) { return t; }});",
            "UnsupportedOperation",
        ),
        ("parse(#E, \"1\", allowAmbiguity=1);", "UnexpectedType"),
        ("parser(#E, maxAmbDepth=2147483648);", "Java"),
        (
            "parse(#E, \"!\", allowRecovery=true, maxRecoveryAttempts=0);",
            "ParseError",
        ),
        (
            "parse(#E, \"1-!\", allowRecovery=true, maxRecoveryTokens=0);",
            "ParseError",
        ),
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
fn parser_callables_keep_the_options_from_creation() {
    let mut session = Session::new();
    let modules = modules();
    for (name, code) in [
        ("import", "import AmbCases;"),
        ("import-tree", "import ParseTree;"),
        (
            "forest",
            "E(value,loc) forest = parser(#E, allowAmbiguity=true);",
        ),
        (
            "pruned",
            "E(value,loc) pruned = parser(#E, allowAmbiguity=true, maxAmbDepth=0);",
        ),
        (
            "recover",
            "E(value,loc) recover = parser(#E, allowRecovery=true);",
        ),
    ] {
        run(&mut session, &modules, name, code);
    }
    for (name, code) in [
        (
            "allow",
            r#"amb({_,_}) := forest("1-2-3", |test:///input|);"#,
        ),
        ("prune", r#"!(amb(_) := pruned("1-2-3", |test:///input|));"#),
        (
            "origin",
            r#"forest("1-2-3", |test:///input|).src == |test:///input|(0,5,<1,0>,<1,5>);"#,
        ),
        (
            "clean",
            r#"recover("1-2", |test:///input|) == parse(#E,"1-2",|test:///input|);"#,
        ),
        (
            "clean-direct",
            r#"parse(#E, "1-2", allowRecovery=true) == parse(#E,"1-2");"#,
        ),
        (
            "extra-factory-keyword",
            r#"parse(#E,"1-2", unknown=true) == parse(#E,"1-2");"#,
        ),
        (
            "extra-call-keyword",
            r#"amb({_,_}) := forest("1-2-3", |test:///input|, allowAmbiguity=false);"#,
        ),
        ("equality", "!(forest == forest) && !(forest == pruned);"),
    ] {
        assert_eq!(run(&mut session, &modules, name, code), "true", "{name}");
    }
    for (code, kind) in [
        (r#"recover("1-2-3", |test:///input|);"#, "Ambiguity"),
        (r#"recover("!", |test:///input|);"#, "ParseError"),
        (r#"forest("1-2-3");"#, "CallFailed"),
    ] {
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///repl/parser-options",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert_eq!(result.diagnostic.unwrap().kind, kind, "{code}");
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
