//! Element assignment can change a collection in place (D59). These cases check
//! that the change is not visible through other values and that a failed
//! assignment keeps the old value.

use rascal_wasm_interpreter::Session;

/// Evaluate the commands in one session and give the last value or error kind.
fn run(commands: &[&str]) -> String {
    let mut session = Session::new();
    let mut last = String::new();
    for (i, command) in commands.iter().enumerate() {
        let result = session.evaluate(&format!("test:///{i}"), command);
        last = match result.diagnostic {
            Some(diagnostic) => format!("error: {}", diagnostic.kind),
            None => result.value.unwrap_or_default(),
        };
    }
    last
}

#[test]
fn another_holder_keeps_the_old_collection() {
    assert_eq!(
        run(&[
            "m = (\"a\": 1);",
            "old = m;",
            "m[\"a\"] = 2;",
            "m[\"b\"] = 3;",
            "<old, m>;"
        ]),
        "<(\"a\":1),(\"a\":2,\"b\":3)>"
    );
    assert_eq!(
        run(&["xs = [1, 2];", "old = xs;", "xs[0] = 9;", "<old, xs>;"]),
        "<[1,2],[9,2]>"
    );
    assert_eq!(
        run(&["list[value] xs = [1];", "xs[0] = xs;", "xs;"]),
        "[[1]]"
    );
}

#[test]
fn a_failed_assignment_keeps_the_value() {
    let mismatch = run(&["map[str, int] m = (\"a\": 1);", "m[\"a\"] = \"x\";"]);
    assert_eq!(mismatch, "error: UnexpectedType");
    assert_eq!(
        run(&["map[str, int] m = (\"a\": 1);", "m[\"a\"] = \"x\";", "m;"]),
        "(\"a\":1)"
    );
    assert_eq!(
        run(&["list[int] xs = [1];", "xs[0] = \"x\";", "xs;"]),
        "[1]"
    );
    assert_eq!(run(&["xs = [1];", "xs[3] = 2;", "xs;"]), "[1]");
    assert_eq!(
        run(&["m = (\"a\": 1);", "m[\"b\"] += 1;", "m;"]),
        "(\"a\":1)"
    );
}

#[test]
fn an_update_uses_the_value_that_it_read() {
    // The key expression changes the variable after the statement read it.
    assert_eq!(
        run(&[
            "map[str, int] m = (\"a\": 1);",
            "str key() { m = (\"z\": 0); return \"b\"; }",
            "m[key()] = 2;",
            "m;"
        ]),
        "(\"a\":1,\"b\":2)"
    );
}

#[test]
fn repeated_updates_keep_order_and_types() {
    assert_eq!(
        run(&[
            "map[int, int] m = ();",
            "for (i <- [0..4]) { m[i] = i; m[0] += 1; }",
            "m;"
        ]),
        "(0:4,1:1,2:2,3:3)"
    );
    // An inferred variable takes the least upper bound of its element types.
    assert_eq!(run(&["xs = [1, 2];", "xs[1] = \"b\";", "xs;"]), "[1,\"b\"]");
}

#[test]
fn an_append_in_place_is_not_visible_through_other_values() {
    assert_eq!(
        run(&[
            "xs = [1];",
            "old = xs;",
            "xs += [2];",
            "xs += 3;",
            "<old, xs>;"
        ]),
        "<[1],[1,2,3]>"
    );
    assert_eq!(run(&["xs = [1, 2];", "xs += xs;", "xs;"]), "[1,2,1,2]");
    assert_eq!(
        run(&["list[int] xs = [1];", "xs += [\"x\"];", "xs;"]),
        "[1]"
    );
    assert_eq!(
        run(&["list[int] xs = [1];", "xs += \"x\";"]),
        "error: UnexpectedType"
    );
    assert_eq!(run(&["xs = [1];", "xs += \"b\";", "xs;"]), "[1,\"b\"]");
}
