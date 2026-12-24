//! Compare unchanged upstream test modules through the native session API.
use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{cell::Cell, env, fs, path::Path};

#[derive(Deserialize)]
struct Reference {
    module_budget: usize,
    call_budget: usize,
    module: Module,
}

#[derive(Deserialize)]
struct Module {
    module: String,
    path: String,
    load: Value,
    tests: Vec<Test>,
}

#[derive(Deserialize)]
struct Test {
    name: String,
    line: usize,
    status: String,
    reason: Option<String>,
    expected: Option<String>,
    exception_kind: Option<ExceptionKind>,
    #[serde(default)]
    property: bool,
}

/// The fixed seed of native property tests (D48).
const PROPERTY_SEED: u64 = 1;
/// A property test makes up to 500 calls. It gets this many call budgets, so that
/// a test that does not stop ends before the module time limit.
const PROPERTY_BUDGET_FACTOR: usize = 4;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ExceptionKind {
    Rascal,
    Jvm,
}

fn status(result: &Evaluation) -> &'static str {
    match result.diagnostic.as_ref().map(|d| d.kind.as_str()) {
        Some("Interrupted" | "ResourceLimit") => "resource_limit",
        Some(kind) if kind.starts_with("Unsupported") => "unsupported",
        Some(_) => "error",
        None if result.value.as_deref() == Some("true") => "passed",
        None => "failed",
    }
}

fn run_test(
    session: &mut Session,
    module: &str,
    test: &Test,
    exception_helpers: &mut bool,
    call_budget: usize,
) -> (&'static str, Evaluation) {
    if test.property {
        // The runtime checks `@expected` for each try.
        let polls = Cell::new(0);
        let budget = call_budget.saturating_mul(PROPERTY_BUDGET_FACTOR);
        let name = format!("{module}::\\{}", test.name);
        let result =
            session.run_property_test("test:///upstream/property", &name, PROPERTY_SEED, &|| {
                polls.set(polls.get() + 1);
                polls.get() > budget
            });
        return (status(&result), result);
    }
    let call = format!("{module}::\\{}();", test.name);
    let command = match test.exception_kind {
        None => call,
        Some(ExceptionKind::Rascal) => {
            if !*exception_helpers {
                for import in ["import Type;", "import Node;"] {
                    let result = session.evaluate("test:///upstream/exception-helpers", import);
                    if result.diagnostic.is_some() {
                        return (status(&result), result);
                    }
                }
                *exception_helpers = true;
            }
            let expected = serde_json::to_string(test.expected.as_ref().unwrap())
                .unwrap()
                .replace('<', "\\<")
                .replace('>', "\\>")
                .replace('\'', "\\'");
            format!(
                "{{ bool matched = false;
                    try {{ {call} }}
                    catch str caught: matched = caught == {expected};
                    catch node caught: matched = Type::typeOf(caught) != (#node).symbol
                        && Node::getName(caught) == {expected};
                    catch: matched = false;
                    matched;
                }}"
            )
        }
        // A Rascal throw and a JVM exception class are separate reference results.
        // Catch Rascal values before checking the class reported as a native diagnostic.
        Some(ExceptionKind::Jvm) => format!("{{ try {{ {call} }} catch: ; false; }}"),
    };
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///upstream/call", &command, &|| {
        polls.set(polls.get() + 1);
        polls.get() > call_budget
    });
    let outcome = match (test.exception_kind, result.diagnostic.as_ref()) {
        (Some(ExceptionKind::Jvm), Some(diagnostic))
            if test.expected.as_deref() == Some(diagnostic.kind.as_str()) =>
        {
            "passed"
        }
        _ => status(&result),
    };
    (outcome, result)
}

fn main() {
    let path = env::args().nth(1).expect("Supply a reference JSON path.");
    let Reference {
        module_budget,
        call_budget,
        module,
    } = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let path = Path::new("stdlib").join(&module.path);
    let source = format!("stdlib:///{}", module.path);
    let code = fs::read_to_string(path).unwrap();
    let inputs = [ModuleSource {
        source: source.clone(),
        code,
    }];
    let mut session = Session::new();
    #[cfg(not(target_arch = "wasm32"))]
    session.set_native_file_access(true);
    let load = if module.load["status"] == "loaded" {
        let polls = Cell::new(0);
        let result = session
            .evaluate_workspace_with_interrupt(
                "test:///upstream/load",
                "",
                &source,
                &inputs,
                &|| {
                    polls.set(polls.get() + 1);
                    polls.get() > module_budget
                },
            )
            .result;
        if result.diagnostic.is_none() {
            json!({"status": "loaded"})
        } else {
            json!({"status": status(&result), "diagnostic": result.diagnostic})
        }
    } else {
        json!({"status": "reference_failure"})
    };
    println!("{load}");
    let mut exception_helpers = false;
    for test in module.tests {
        let mut observation =
            json!({"name": test.name, "line": test.line, "reference": test.status});
        if let Some(expected) = &test.expected {
            observation["expected"] = json!(expected);
        }
        let outcome = if test.status == "skipped" {
            observation["reason"] = json!(test.reason);
            "skipped"
        } else if test.status == "flaky" {
            "reference_flaky"
        } else if test.status != "passed" {
            "reference_failure"
        } else if load["status"] != "loaded" {
            "blocked_by_module"
        } else {
            let (status, result) = run_test(
                &mut session,
                &module.module,
                &test,
                &mut exception_helpers,
                call_budget,
            );
            observation["value"] = json!(result.value);
            observation["diagnostic"] = json!(result.diagnostic);
            if test.property && !result.output.is_empty() {
                observation["output"] = json!(result.output);
            }
            status
        };
        observation["status"] = json!(outcome);
        println!("{observation}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metadata_keeps_direct_calls_and_checks_expected_results() {
        let source = "test:///Annotated.rsc";
        let inputs = [ModuleSource {
            source: source.into(),
            code: r#"module Annotated
                data Problem = problem();
                @expected{problem} test bool throwsConstructor() { throw problem(); }
                @expected{bad <input>} test bool throwsString() { throw "bad \<input\>"; }
                @expected{problem} test bool throwsNode() { throw "problem"(); }
                @expected{problem} test bool returnsTrue() = true;
                @expected{UndeclaredVariable} test bool undeclared() = absent;
                @ignoreInterpreter{} test bool ignored() = false;
                @ignoreInterpreter{} test bool ignoredAppend() = [1] << 2 == [1,2];
                @ignoreInterpreter{} test bool ignoredInsert() = 1 >> [2] == [1,2];
                @ignoreCompiler{} test bool interpreterOnly() = true;
                @expect{problem} @ignoreAnnotations @tries{10} @maxDepth{2} @maxWidth{3}
                test bool otherTestMetadata() = true;
            "#
            .into(),
        }];
        let mut session = Session::new();
        let load =
            session
                .evaluate_workspace_with_interrupt("test:///load", "", source, &inputs, &|| false);
        assert!(load.result.diagnostic.is_none(), "{load:?}");

        let mut helpers = false;
        for (name, expected, exception_kind, outcome) in [
            (
                "throwsConstructor",
                "problem",
                ExceptionKind::Rascal,
                "passed",
            ),
            (
                "throwsString",
                "bad <input>",
                ExceptionKind::Rascal,
                "passed",
            ),
            ("throwsNode", "problem", ExceptionKind::Rascal, "failed"),
            ("returnsTrue", "problem", ExceptionKind::Rascal, "failed"),
            (
                "undeclared",
                "UndeclaredVariable",
                ExceptionKind::Rascal,
                "error",
            ),
            (
                "undeclared",
                "UndeclaredVariable",
                ExceptionKind::Jvm,
                "passed",
            ),
            ("throwsString", "bad <input>", ExceptionKind::Jvm, "failed"),
        ] {
            let test = Test {
                name: name.into(),
                line: 1,
                status: "passed".into(),
                reason: None,
                expected: Some(expected.into()),
                exception_kind: Some(exception_kind),
            };
            let (actual, result) =
                run_test(&mut session, "Annotated", &test, &mut helpers, 1_000_000);
            assert_eq!(actual, outcome, "{name}: {result:?}");
        }

        for (name, expected) in [
            ("ignored", "false"),
            ("interpreterOnly", "true"),
            ("otherTestMetadata", "true"),
        ] {
            let result = session.evaluate("test:///direct", &format!("Annotated::{name}();"));
            assert!(result.diagnostic.is_none(), "{result:?}");
            assert_eq!(result.value.as_deref(), Some(expected));
        }
        for name in ["ignoredAppend", "ignoredInsert"] {
            let result = session.evaluate("test:///direct", &format!("Annotated::{name}();"));
            assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
        }
    }
}
