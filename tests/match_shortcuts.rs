//! Loops over tuples and set patterns use short paths. A failed match must still
//! keep the variables that it set before the failure.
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
fn a_failed_set_match_keeps_its_variables() {
    for (code, expected) in [
        (
            "{ int x; int y; bool b = {x, y} := {1}; <b, x>; }",
            "<false,1>",
        ),
        ("{ int x; bool b = {x} := {1, 2}; <b, x>; }", "<false,2>"),
        (
            "{ set[int] s; bool b = {s, 3} := {1, 2, 3}; <b, s>; }",
            "<false,3>",
        ),
        ("{<x, y>} := {<1, 2>, <3, 4>}", "false"),
        ("{x, x} := {1}", "true"),
    ] {
        assert_eq!(value(code), expected, "{code}");
    }
}

#[test]
fn a_tuple_generator_binds_each_element() {
    for (code, expected) in [
        ("[<x, y> | <x, y> <- [<1, 2>, <3, 4>]]", "[<1,2>,<3,4>]"),
        ("[x | <int x, str _> <- [<1, 2>, <3, \"a\">]]", "[3]"),
        ("[x | <x, x> <- [<1, 1>, <1, 2>]]", "[1]"),
        ("{ list[value] l = [<1, 2>, 3]; [x | <x, _> <- l]; }", "[1]"),
        (
            "{ int x; bool b = any(<x, str s> <- [<1, 2>, <3, 4>]); <b, x>; }",
            "<false,3>",
        ),
    ] {
        assert_eq!(value(code), expected, "{code}");
    }
}
