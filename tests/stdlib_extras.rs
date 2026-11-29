use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn source_and_math_minimum_keep_distinct_arities() {
    let modules = [
        ModuleSource {
            source: "workspace:///Minimums.rsc".into(),
            code: "module Minimums\nimport CollectionMinimum;\nimport util::Math;\nvalue answers() = <min(2,3),min({4,5})>;".into(),
        },
        ModuleSource {
            source: "workspace:///CollectionMinimum.rsc".into(),
            code: "module CollectionMinimum\nint min(set[int] args) = 4;".into(),
        },
    ];
    let result = Session::new()
        .evaluate_workspace_with_interrupt(
            "test:///math-overload",
            "answers();",
            &modules[0].source,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("<2,4>"));
}

#[test]
fn sort_binds_tuple_labels_from_the_comparator() {
    let mut session = Session::new();
    let source = "test:///sort-tuple-labels";
    for declaration in [
        "import Set;",
        "import List;",
        "alias WordSim = tuple[str word,int sim];",
    ] {
        let result = session.evaluate(source, declaration);
        assert!(result.diagnostic.is_none(), "{result:?}");
    }
    for (collection, expected) in [
        ("{<\"hi\",1>}", "[\"hi\"]"),
        ("{}", "[]"),
        ("[<\"hi\",1>]", "[\"hi\"]"),
        ("[]", "[]"),
    ] {
        let result = session.evaluate(
            source,
            &format!(
                "sort({collection}, bool (WordSim x, WordSim y) {{ return x.sim < y.sim; }}).word;"
            ),
        );
        assert!(result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.value.as_deref(), Some(expected));
    }
}

#[test]
fn source_split_overloads_keep_string_and_list_split_available() {
    let module = ModuleSource {
        source: "workspace:///SplitNames.rsc".into(),
        code: r#"module SplitNames
import String;
import List;
private list[str] split(str qname) = split("::", qname);
bool observations() = split("a::b") == ["a", "b"] && split([1,2]) == <[1],[2]>;"#
            .into(),
    };
    let active = module.source.clone();
    let result = Session::new()
        .evaluate_workspace_with_interrupt(
            "test:///split-overloads",
            "observations();",
            &active,
            &[module],
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some("true"));
}

#[test]
fn collection_expansion_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/collection-library-cases.json"
    ))
    .unwrap();
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reference/collection-library-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(observations) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(expected["passed"], true, "{}", case["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let code = case["command"].as_str().unwrap();
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, code);
        let kind = if expected["error"] == "Throw" {
            case["expectedKind"].as_str()
        } else {
            expected["error"].as_str()
        };
        if let Some(kind) = kind {
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}, got {actual:?}"));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {actual:?}",
                expected["actual"]
            ));
        }
        if let Some(diagnostic) = actual.diagnostic {
            assert_eq!(diagnostic.location.source, source);
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}: {diagnostic:?}"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn collection_expansion_interrupts_and_preserves_captured_state() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///extra", "import List;")
        .diagnostic
        .is_none());
    assert!(session
        .evaluate("test:///extra", "int calls=0;")
        .diagnostic
        .is_none());
    assert!(session
        .evaluate(
            "test:///extra",
            "bool wait(int a,int b){calls+=1;while(true){calls+=0;}return a<b;}"
        )
        .diagnostic
        .is_none());
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///extra", "sort([2,1],wait);", &|| {
        polls.set(polls.get() + 1);
        polls.get() > 20_000
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert_eq!(
        session.evaluate("test:///extra", "calls;").value.as_deref(),
        Some("1")
    );
    assert_eq!(
        session
            .evaluate(
                "test:///extra",
                "sort([2,1],bool(int a,int b){return a<b;});"
            )
            .value
            .as_deref(),
        Some("[1,2]")
    );
    let result = session.evaluate("test:///extra", "a;");
    assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredVariable");
}

#[test]
fn powerset_and_range_loops_check_interruption() {
    for (module, command) in [
        (
            "Set",
            "power({0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19});",
        ),
        ("List", "upTill(1000000);"),
    ] {
        let mut session = Session::new();
        assert!(session
            .evaluate("test:///extra", &format!("import {module};"))
            .diagnostic
            .is_none());
        let polls = Cell::new(0);
        let result = session.evaluate_with_interrupt("test:///extra", command, &|| {
            polls.set(polls.get() + 1);
            polls.get() > 5000
        });
        assert_eq!(result.diagnostic.unwrap().kind, "Interrupted", "{command}");
        assert_eq!(
            session.evaluate("test:///extra", "1+2;").value.as_deref(),
            Some("3")
        );
    }
}

#[test]
fn unsupported_counts_and_missing_functions_have_explicit_errors() {
    let mut session = Session::new();
    assert!(session
        .evaluate("test:///extra", "import List;")
        .diagnostic
        .is_none());
    for code in [
        "upTill(-1);",
        "upTill(2147483648);",
        "upTill(999999999999999999999);",
    ] {
        let result = session.evaluate("test:///extra", code);
        assert_eq!(
            result.diagnostic.unwrap().kind,
            "UnsupportedOperation",
            "{code}"
        );
    }
    let result = session.evaluate("test:///extra", "dropWhile([1],bool(int x){return true;});");
    assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredVariable");
}
