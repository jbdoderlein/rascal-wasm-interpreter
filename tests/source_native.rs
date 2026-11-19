use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn source_native_graph_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/source-native/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/source-native/results.json")).unwrap();
    assert_eq!(cases.len(), reference.len());
    let modules = [ModuleSource {
        source: "test:///Main.rsc".into(),
        code: "module Main".into(),
    }];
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
                "test:///source-native",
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

fn graph_fixture() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "test:///Main.rsc".into(),
            code: "module Main import analysis::graphs::Graph;".into(),
        },
        ModuleSource {
            source: "test:///Graph.rsc".into(),
            code: include_str!("../experiments/source-native/fixtures/Graph.rsc").into(),
        },
    ]
}
fn workspace(
    session: &mut Session,
    modules: &[ModuleSource],
    code: &str,
) -> rascal_wasm_interpreter::Evaluation {
    session
        .evaluate_workspace_with_interrupt(
            "test:///source-native-command",
            code,
            &modules[0].source,
            modules,
            &|| false,
        )
        .result
}

#[test]
fn unknown_native_declarations_block_reload_without_initializing_globals() {
    let mut session = Session::new();
    let good = graph_fixture();
    let result = workspace(&mut session, &good, "int kept=7;");
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.output, "init\n");
    for (from, to) in [
        ("org.rascalmpl.library.Prelude", "unknown.Class"),
        ("@javaClass{org.rascalmpl.library.Prelude}", ""),
        ("shortestPathPair(Graph[&T]", "unknownPath(Graph[&T]"),
        ("java list[&T]", "java set[&T]"),
        ("alias Graph[&T]=rel[&T,&T]", "alias Graph[&T]=list[&T]"),
        ("&T From,&T To", "&T From,&T From"),
        ("&T From,&T To", "&T From,&T _"),
        ("&T From,&T To", "&T From,&T To, int option=0"),
        ("&T From,&T To", "&T From,&T To..."),
        (
            "@javaClass{org.rascalmpl.library.Prelude}",
            "@javaClass{org.rascalmpl.library.Prelude} @javaClass{org.rascalmpl.library.Prelude}",
        ),
    ] {
        let mut bad = good.clone();
        bad[1].code = bad[1].code.replace(from, to);
        let result = workspace(&mut session, &bad, "kept=99;");
        let diagnostic = result
            .diagnostic
            .expect("The unsupported native declaration must reject reload.");
        assert_eq!(
            diagnostic.kind, "UnsupportedOperation",
            "{from}: {diagnostic:?}"
        );
        assert_eq!(diagnostic.location.source, "test:///Graph.rsc");
        assert!(
            diagnostic.location.offset + diagnostic.location.length <= bad[1].code.chars().count()
        );
        assert_eq!(result.output, "");
        let retained = workspace(&mut session, &good, "kept;");
        assert!(retained.diagnostic.is_none(), "{retained:?}");
        assert_eq!(retained.value.as_deref(), Some("7"));
        assert_eq!(retained.output, "");
    }
    let mut wrong_namespace = good.clone();
    wrong_namespace[0].code = "module Main import Unregistered;".into();
    wrong_namespace[1].code = wrong_namespace[1]
        .code
        .replace("module analysis::graphs::Graph", "module Unregistered");
    assert_eq!(
        workspace(&mut session, &wrong_namespace, "")
            .diagnostic
            .unwrap()
            .kind,
        "UnsupportedOperation"
    );
}

#[test]
fn source_native_functions_and_source_wrappers_retain_their_scopes_after_reload() {
    let mut modules = graph_fixture();
    let mut session = Session::new();
    for code in [
        "import analysis::graphs::Graph;",
        "list[int](rel[int,int],int,int) saved=marked;",
        "list[int](rel[int,int],int,int) native=shortestPathPair;",
    ] {
        let result = workspace(&mut session, &modules, code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    modules[1].code = modules[1].code.replace("return 3;", "return 4;");
    for code in [
        "marked({<1,2>},1,2)==[1,2,4] && saved({<1,2>},1,2)==[1,2,3];",
        "native({<1,2>,<2,3>},1,3)==[1,2,3];",
    ] {
        let result = workspace(&mut session, &modules, code);
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some("true"));
    }
    session.reset();
    assert_eq!(
        session
            .evaluate("test:///reset", "saved({<1,2>},1,2);")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn native_graph_interruption_keeps_arguments_and_repl_bindings() {
    let modules = graph_fixture();
    let mut session = Session::new();
    for code in [
        "import analysis::graphs::Graph;",
        "rel[int,int] edges={<0,1>};",
        "int kept=7;",
    ] {
        let result = workspace(&mut session, &modules, code);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    let code = "shortestPathPair(edges,0,9999);";
    let baseline = Cell::new(0);
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///native-interrupt",
            code,
            &modules[0].source,
            &modules,
            &|| {
                baseline.set(baseline.get() + 1);
                false
            },
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("[]"));
    let result = workspace(&mut session, &modules, "edges={<x,x+1>|x<-[0..1000]};");
    assert!(result.diagnostic.is_none(), "{result:?}");
    let polls = Cell::new(0);
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///native-interrupt",
            code,
            &modules[0].source,
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > baseline.get() + 5000
            },
        )
        .result;
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    let result = workspace(
        &mut session,
        &modules,
        "kept==7 && edges=={<x,x+1>|x<-[0..1000]};",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
    let result = workspace(&mut session, &modules, "shortestPathPair({<1,2>},1,2);");
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("[1,2]"));
}

#[test]
fn native_generic_parameters_can_be_renamed() {
    let mut modules = graph_fixture();
    modules[1].code = modules[1].code.replace("&T", "&X");
    let result = Session::new().evaluate("test:///not-imported", "shortestPathPair({<1,2>},1,2);");
    assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredVariable");
    let mut session = Session::new();
    for code in [
        "import analysis::graphs::Graph;",
        "shortestPathPair({<1,2>},1,2)==[1,2];",
    ] {
        let result = workspace(&mut session, &modules, code);
        assert!(result.diagnostic.is_none(), "{result:?}");
        if code.ends_with("[1,2];") {
            assert_eq!(result.value.as_deref(), Some("true"));
        }
    }
}
