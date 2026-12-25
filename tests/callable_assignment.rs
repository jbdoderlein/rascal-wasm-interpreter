//! An assignment to the name of a function or constructor adds a local variable.
//! The pinned JVM gave the expected results (Environment.storeVariable and
//! AssignableEvaluator.newResult).
use rascal_wasm_interpreter::{ModuleSource, Session};

const LIBRARY: &str = "module Library
data D = dt(int a) | dt(str b) | single(int c);
D dt(list[int] xs, int f) = dt(f);
int two(int x) = x;
int two(str x) = 2;
";
const MAIN: &str = "module Main
import Library;
int own(int x) = x;
int own2() = own(1);
int ov(int x) = x;
int ov(int x, int y) = x;
int ov2() = ov(3);
";

/// Run the body in a function of the main module.
fn evaluate(body: &str) -> String {
    let main = format!("{MAIN}value run() {body}\n");
    let modules = [("Library", LIBRARY), ("Main", &main)].map(|(name, code)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    });
    let result = Session::new()
        .evaluate_workspace_with_interrupt(
            "test:///command",
            "run();",
            "test:///Main.rsc",
            &modules,
            &|| false,
        )
        .result;
    match result.diagnostic {
        Some(diagnostic) => format!("error: {}", diagnostic.kind),
        None => result.value.unwrap_or_default(),
    }
}

#[test]
fn different_numbers_of_parameters_permit_each_value() {
    for (code, expected) in [
        ("{ dt = 5; return dt; }", "5"),
        ("{ dt = 5; dt = \"s\"; return dt; }", "\"s\""),
        ("{ ov = 5; { ov = 6; } return <ov, ov2()>; }", "<6,3>"),
        ("{ <ov, x> = <5, 6>; return <ov, x>; }", "<5,6>"),
        ("{ ov ?= 5; return ov(1); }", "1"),
        ("{ ov = 5; int z = ov; return z; }", "error: UnexpectedType"),
    ] {
        assert_eq!(evaluate(code), expected, "{code}");
    }
}

#[test]
fn one_function_type_rejects_other_values() {
    for name in ["single", "two", "own"] {
        let code = format!("{{ {name} = 5; return 1; }}");
        assert_eq!(evaluate(&code), "error: UnexpectedType", "{code}");
    }
}

#[test]
fn the_declared_function_does_not_change() {
    let code = "{ own = int(int y) { return y + 1; }; return <own(1), own2()>; }";
    assert_eq!(evaluate(code), "<2,1>");
    assert_eq!(evaluate("{ if (true) { ov = 5; } return ov(1); }"), "1");
}
