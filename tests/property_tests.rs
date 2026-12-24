//! Property tests with random arguments (D48).
//! Reference: `TestEvaluator.runTests` and `QuickCheck.test` in the pinned Rascal source.
use rascal_wasm_interpreter::{Evaluation, ModuleSource, Session};

const MODULE: &str = r#"module P
import List;
data D = leaf() | pair(D left, D right) | label(str name, int size = 0);
data Box[&T] = box(&T item);
alias Pairs = rel[int, str];
test bool reverseTwice(list[int] xs) = reverse(reverse(xs)) == xs;
test bool alwaysFalse(int x) = false;
@expected{IndexOutOfBounds} test bool throwsExpected(list[int] xs) = [][0] == 1;
@expected{IndexOutOfBounds} test bool missingException(int x) = true;
test bool throwsOther(int x) { throw "other"; }
test bool dataValues(D d) = d == d && d is leaf || d is pair || d is label;
test bool parameterizedData(Box[int] b) = int _ := b.item;
test bool anyValue(value v) = v == v;
test bool parameters(&T x, list[&T] xs) = [x, *xs] == [x] + xs;
test bool reifiedType(type[value] t) = t == #value;
test bool aliases(Pairs r) = r == {<a, b> | <a, b> <- r};
test bool everyLeafType(bool b, num n, rat q, real r, str s, loc l, datetime d, node x, tuple[int, str] t, map[str, int] m, set[int] xs)
    = true;
test bool noParameters() = true;
"#;

fn session() -> Session {
    let mut session = Session::new();
    let inputs = [ModuleSource {
        source: "test:///P.rsc".into(),
        code: MODULE.into(),
    }];
    let result = session
        .evaluate_workspace_with_interrupt("test:///load", "", "test:///P.rsc", &inputs, &|| false)
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    session
}

fn run(session: &mut Session, name: &str, seed: u64) -> Evaluation {
    session.run_property_test("test:///property", &format!("P::{name}"), seed, &|| false)
}

#[test]
fn passing_properties_hold_for_every_try() {
    let mut session = session();
    for name in [
        "reverseTwice",
        "throwsExpected",
        "dataValues",
        "parameterizedData",
        "anyValue",
        "parameters",
        "reifiedType",
        "aliases",
        "everyLeafType",
        "noParameters",
    ] {
        for seed in [1, 2, 3] {
            let result = run(&mut session, name, seed);
            assert!(result.diagnostic.is_none(), "{name} {seed}: {result:?}");
            assert_eq!(
                result.value.as_deref(),
                Some("true"),
                "{name} {seed}: {result:?}"
            );
        }
    }
}

#[test]
fn failures_report_the_seed_and_the_arguments() {
    let mut session = session();
    let result = run(&mut session, "alwaysFalse", 7);
    assert_eq!(result.value.as_deref(), Some("false"));
    assert!(result
        .output
        .starts_with("Test failed at try 1 with seed 7: the test returned false."));
    assert!(result.output.contains("Arguments: "));

    let result = run(&mut session, "missingException", 7);
    assert_eq!(result.value.as_deref(), Some("false"));
    assert!(result
        .output
        .contains("did not throw the expected exception IndexOutOfBounds"));

    let result = run(&mut session, "throwsOther", 7);
    assert!(result.diagnostic.is_some(), "{result:?}");
    assert!(result.output.contains("the test threw an exception."));
}

#[test]
fn a_seed_gives_the_same_arguments() {
    let mut session = session();
    let first = run(&mut session, "alwaysFalse", 11).output;
    let second = run(&mut session, "alwaysFalse", 11).output;
    assert_eq!(first, second);
}

#[test]
fn an_expression_that_is_not_one_function_is_an_error() {
    let mut session = session();
    let result = session.run_property_test("test:///property", "1 + 2", 1, &|| false);
    assert_eq!(
        result.diagnostic.map(|d| d.kind).as_deref(),
        Some("UnsupportedOperation")
    );
}

#[test]
fn property_uses_the_test_declaration_in_an_overload_set() {
    let mut session = Session::new();
    for code in [
        "bool check(value x) = false;",
        "test bool check(int x) = true;",
    ] {
        let result = session.evaluate("test:///property-overload", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    }
    let result = session.run_property_test("test:///property-overload", "check", 7, &|| false);
    assert_eq!(result.value.as_deref(), Some("true"), "{result:?}");
}
