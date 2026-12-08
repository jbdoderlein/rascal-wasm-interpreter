use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session};

fn sources(helper: i32) -> Vec<ModuleSource> {
    [
        ("A", "module A public int count=1; default int helper()=10; int f(int n){if(count==2) fail f; return helper()+count+n;} int increment(){count+=1; return count;} int countValue()=count;".into()),
        ("B", "module B import A; int via(int n)=f(n);".into()),
        ("Main", format!("module Main extend A; extend B; int helper()={helper}; int select(int n)=f(n);")),
    ].into_iter().map(|(name,code)|ModuleSource{source:format!("test:///{name}.rsc"),code}).collect()
}
fn run(session: &mut Session, modules: &[ModuleSource], code: &str) -> Evaluation {
    session
        .evaluate_workspace_with_interrupt(
            "test:///dispatch-repl",
            code,
            "test:///Main.rsc",
            modules,
            &|| false,
        )
        .result
}
fn value(result: Evaluation, expected: &str) {
    assert!(result.diagnostic.is_none(), "{result:?}");
    assert_eq!(result.value.as_deref(), Some(expected));
}

#[test]
fn equivalent_boolean_defaults_follow_nonmatching_constructor_clauses() {
    let modules = [
        ("Shape", "module Shape data Shape(bool filled=true) = square() | circle() | triangle();"),
        ("Aa", "module Aa import Shape; bool testShape(square()) = true; default bool testShape(Shape _) = false;"),
        ("BB", "module BB import Shape; bool testShape(circle(filled=true)) = true; default bool testShape(Shape _) = false;"),
        ("Main", "module Main import Shape; import Aa; import BB; bool forTriangle() = testShape(triangle());"),
    ].map(|(name, code)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    });
    value(
        run(&mut Session::new(), &modules, "forTriangle();"),
        "false",
    );
}

#[test]
fn unrelated_concrete_patterns_do_not_block_a_default_clause() {
    let modules = [
        (
            "Aa",
            r#"@bootstrapParser module Aa
import ParseTree;
import lang::rascal::\syntax::Rascal;
str inspect(current: (Expression) `1`) = "expression";"#,
        ),
        (
            "BB",
            r#"@bootstrapParser module BB
import ParseTree;
import lang::rascal::\syntax::Rascal;
str inspect(current: (Expression) `2`) = "other expression";"#,
        ),
        (
            "Main",
            r#"@bootstrapParser module Main
import Aa;
import BB;
import ParseTree;
import lang::rascal::\syntax::Rascal;
default str inspect(Tree _) = "fallback";
str inspectName() = inspect((Name) `item`);
str inspectDifferentExpression() = inspect((Expression) `3`);"#,
        ),
    ]
    .into_iter()
    .map(|(name, code)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    })
    .collect::<Vec<_>>();
    let mut session = Session::new();
    for command in ["inspectName();", "inspectDifferentExpression();"] {
        value(run(&mut session, &modules, command), r#""fallback""#);
    }
}

#[test]
fn inherited_functions_keep_rebound_state_and_imported_fallbacks() {
    let mut session = Session::new();
    let modules = sources(100);
    value(run(&mut session, &modules, "select(3);"), "104");
    value(run(&mut session, &modules, "via(3);"), "104");
    assert!(run(&mut session, &modules, "import B;")
        .diagnostic
        .is_none());
    value(run(&mut session, &modules, "B::via(3);"), "14");
    value(run(&mut session, &modules, "A::f(3);"), "14");
    value(run(&mut session, &modules, "increment();"), "2");
    // Local f fails. Its imported alternative reads A's original count and helper.
    value(run(&mut session, &modules, "select(3);"), "14");
    value(run(&mut session, &modules, "A::countValue();"), "1");
    value(run(&mut session, &modules, "increment();"), "3");
    value(run(&mut session, &modules, "select(3);"), "106");
}

#[test]
fn retained_dispatch_keeps_both_old_environments_after_reload() {
    let mut session = Session::new();
    let modules = sources(100);
    let saved = run(&mut session, &modules, "int(int) saved=select;");
    assert!(saved.diagnostic.is_none(), "{saved:?}");
    value(run(&mut session, &modules, "increment();"), "2");
    let replacement = sources(200);
    value(run(&mut session, &replacement, "select(3);"), "204");
    value(run(&mut session, &replacement, "A::increment();"), "2");
    // The old local alternative fails into the old imported A, whose count remains one.
    value(run(&mut session, &replacement, "saved(3);"), "14");
    let mut invalid = replacement.clone();
    invalid[2].code = "module Main int select(int n)=;".into();
    assert!(run(&mut session, &invalid, "saved=select;")
        .diagnostic
        .is_some());
    value(run(&mut session, &replacement, "saved(3);"), "14");
}

#[test]
fn imported_clauses_follow_reference_bucket_order() {
    let mut session = Session::new();
    let modules = [
        ("P", "module P int f(int n)=1;"),
        ("L", "module L int f(int n)=2;"),
        ("Main", "module Main import L; import P; int use()=f(0);"),
    ]
    .into_iter()
    .map(|(name, code)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    })
    .collect::<Vec<_>>();
    value(run(&mut session, &modules, "use();"), "1");
    value(run(&mut session, &modules, "P::f(0);"), "1");
    value(run(&mut session, &modules, "L::f(0);"), "2");
}

#[test]
fn unresolved_bucket_only_rejects_calls_that_reach_it() {
    let modules = [
        ("P", "module P int f(int n){if(n == 0) fail f; return 1;}"),
        ("Ab", "module Ab int f(int n)=2;"),
        ("BC", "module BC int f(int n)=3;"),
        (
            "Main",
            "module Main import Ab; import BC; import P;
int use(int n)=f(n);
int local(int n) { int f = n; { return f; } }",
        ),
    ]
    .into_iter()
    .map(|(name, code)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    })
    .collect::<Vec<_>>();
    let mut session = Session::new();
    value(run(&mut session, &modules, "use(1);"), "1");
    let error = run(&mut session, &modules, "use(0);").diagnostic.unwrap();
    assert_eq!(error.kind, "UnsupportedOperation");
    assert_eq!(error.location.source, "test:///Main.rsc");
    value(run(&mut session, &modules, "Ab::f(0);"), "2");
    value(run(&mut session, &modules, "BC::f(0);"), "3");
    value(run(&mut session, &modules, "use(1);"), "1");
    value(run(&mut session, &modules, "local(9);"), "9");
}

#[test]
fn selected_import_and_extension_cases_match_the_pinned_jvm() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("experiments/imported-dispatch");
    let read = |file| {
        serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(directory.join(file)).unwrap(),
        )
        .unwrap()
    };
    let cases = read("cases.json");
    let observations = read("results.json");
    let checks = read("checks.json");
    let mut modules = vec![ModuleSource {
        source: "test:///Main.rsc".into(),
        code: "module Main".into(),
    }];
    for entry in std::fs::read_dir(directory.join("fixtures")).unwrap() {
        let path = entry.unwrap().path();
        modules.push(ModuleSource {
            source: format!("test:///{}", path.file_name().unwrap().to_str().unwrap()),
            code: std::fs::read_to_string(path).unwrap(),
        });
    }
    let mut session = Session::new();
    let mut failures = vec![];
    for (case, expected) in cases
        .as_array()
        .unwrap()
        .iter()
        .zip(observations.as_array().unwrap())
    {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(expected["passed"], true);
        if case["freshSession"] == true {
            session.reset();
        }
        let name = case["name"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                "test:///Main.rsc",
                &modules,
                &|| false,
            )
            .result;
        if checks["unsupported"].get(name).is_some() {
            if !result.diagnostic.as_ref().is_some_and(|d| {
                matches!(
                    d.kind.as_str(),
                    "UnsupportedOperation" | "UnsupportedOverloading"
                )
            }) {
                failures.push(format!(
                    "{name}: expected explicit unsupported error, got {result:?}"
                ));
            }
        } else if let Some(error) = case["expectedError"].as_str() {
            let error = checks["runtimeErrors"][name].as_str().unwrap_or(error);
            if result.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(error) {
                failures.push(format!("{name}: expected {error}, got {result:?}"));
            } else if name == "qualified-unavailable-module" {
                let diagnostic = result.diagnostic.unwrap();
                assert_eq!(diagnostic.location.source, source);
                assert_eq!(diagnostic.location.offset, 0);
                assert_eq!(diagnostic.location.length, 6);
            } else if name == "overload-wrong-type" {
                let diagnostic = result.diagnostic.unwrap();
                assert_eq!(diagnostic.location.source, "test:///IDXY.rsc");
                assert_eq!(diagnostic.location.begin.line, 11);
                assert_eq!(diagnostic.location.begin.column, 14);
                assert_eq!(diagnostic.location.length, 6);
            } else if name == "narrow-overloaded-value" {
                let diagnostic = result.diagnostic.unwrap();
                assert_eq!(diagnostic.location.source, "test:///IDXY.rsc");
                assert_eq!(diagnostic.location.begin.line, 12);
                assert_eq!(diagnostic.location.begin.column, 20);
                assert_eq!(diagnostic.location.length, 1);
            }
        } else if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {result:?}",
                case["expected"]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
