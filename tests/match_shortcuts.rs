//! Loops over tuples, set patterns, and `is` tests use short paths. They must give the
//! results of the complete matcher.
use rascal_wasm_interpreter::Session;

fn value(code: &str) -> String {
    let result = Session::new().evaluate("test:///command", code);
    assert!(
        result.diagnostic.is_none(),
        "{code}: {:?}",
        result.diagnostic
    );
    result.value.unwrap()
}

#[test]
fn a_set_pattern_compares_the_complete_set() {
    for (code, expected) in [
        ("{<x, y>} := {<1, 2>, <3, 4>}", "false"),
        ("{x} := {1, 2}", "false"),
        ("{int x} := {1, \"a\"}", "false"),
        ("{x, y} := {1, 2, 3}", "false"),
        ("{x, x} := {1}", "true"),
        ("{ if ({x, y} := {1, 2}) x + y; }", "3"),
    ] {
        assert_eq!(value(code), expected, "{code}");
    }
}

#[test]
fn a_constructor_test_filters_a_generator() {
    for (code, expected) in [
        ("[x | node x <- [\"f\"(1), \"g\"(2)], x is f]", "[\"f\"(1)]"),
        ("any(node x <- [\"f\"(1), \"g\"(2)], x is g)", "true"),
        ("all(node x <- [\"f\"(1), \"g\"(2)], x is f)", "false"),
    ] {
        assert_eq!(value(code), expected, "{code}");
    }
    for (code, kind) in [
        ("{ node n; n is f; }", "UninitializedVariable"),
        ("{ value v = 3; v is f; }", "UnsupportedOperation"),
    ] {
        let result = Session::new().evaluate("test:///command", code);
        assert_eq!(result.diagnostic.unwrap().kind, kind, "{code}");
    }
}

#[test]
fn a_tuple_generator_binds_each_element() {
    for (code, expected) in [
        ("[<x, y> | <x, y> <- [<1, 2>, <3, 4>]]", "[<1,2>,<3,4>]"),
        ("[x | <int x, str _> <- [<1, 2>, <3, \"a\">]]", "[3]"),
        ("[x | <x, x> <- [<1, 1>, <1, 2>]]", "[1]"),
        ("{ list[value] l = [<1, 2>, 3]; [x | <x, _> <- l]; }", "[1]"),
    ] {
        assert_eq!(value(code), expected, "{code}");
    }
}
