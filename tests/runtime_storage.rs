//! The storage of scopes, collections, names, and grammars is not visible to a
//! program (D63 to D66). Each case would show a value that was freed too early,
//! an index that is out of date, or a cached result of an earlier declaration.

use rascal_wasm_interpreter::Session;

/// Evaluate the commands in one session and give the last value.
fn run(commands: &[&str]) -> String {
    let mut session = Session::new();
    let mut last = String::new();
    for (i, command) in commands.iter().enumerate() {
        let result = session.evaluate(&format!("test:///{i}"), command);
        assert!(
            result.diagnostic.is_none(),
            "{command}: {:?}",
            result.diagnostic
        );
        last = result.value.unwrap_or_default();
    }
    last
}

/// This loop reuses the slot of each scope that was freed.
const REUSE: &str = "for (i <- [0..100]) { int n = -i; if (int m := n) { n = m; } }";

#[test]
fn a_closure_keeps_the_variables_of_each_kind_of_block() {
    for body in [
        "for (i <- [0..3]) { int k = i * 10; fs += [int() { return k; }]; }",
        "for (i <- [0..3]) { if (int k := i * 10) { fs += [int() { return k; }]; } }",
        "for (i <- [0..3]) switch (i * 10) { case int k: fs += [int() { return k; }]; }",
        "for (i <- [0..3]) visit ([i * 10]) { case int k: fs += [int() { return k; }]; }",
        "fs = [int() { return k; } | i <- [0..3], int k := i * 10];",
        "int j = 0; while (j < 3) { int k = j * 10; fs += [int() { return k; }]; j += 1; }",
        "for (i <- [0..3]) { try { throw i * 10; } catch int k: fs += [int() { return k; }]; }",
    ] {
        let function = format!("list[int()] make() {{ list[int()] fs = []; {body} return fs; }}");
        assert_eq!(
            run(&[
                &function,
                "fs = make();",
                REUSE,
                "make();",
                "[f() | f <- fs];"
            ]),
            "[0,10,20]",
            "{body}"
        );
    }
}

#[test]
fn a_closure_shares_a_variable_that_changes_later() {
    assert_eq!(
        run(&[
            "tuple[int(), void()] counter() { int n = 0; { int step = 2; return <int() { return n; }, void() { n += step; }>; } }",
            "c = counter();",
            "d = counter();",
            "c[1]();",
            REUSE,
            "c[1]();",
            "<c[0](), d[0]()>;",
        ]),
        "<4,0>"
    );
}

#[test]
fn a_large_collection_finds_equal_elements() {
    // Set and map elements are equal in any order, at any depth.
    assert_eq!(
        run(&[
            "import Set;",
            "xs = {{i, i + 1} | i <- [0..100]};",
            "<{41, 40} in xs, {40, 42} in xs, size(xs + {{8, 7}}), xs == {{i + 1, i} | i <- [99..-1]}>;",
        ]),
        "<true,false,100,true>"
    );
}

#[test]
fn a_change_to_a_large_collection_updates_its_lookups() {
    assert_eq!(
        run(&[
            "m = (\"k<i>\": i | i <- [0..100]);",
            "m[\"k50\"];",
            "old = m;",
            "m[\"k50\"] = -1;",
            "m[\"new\"] = 7;",
            "m = m - (\"k10\": 0);",
            "<m[\"k50\"], m[\"new\"], \"k10\" in m, old[\"k50\"], \"new\" in old, \"k10\" in old>;",
        ]),
        "<-1,7,false,50,false,true>"
    );
    assert_eq!(
        run(&[
            "s = {i | i <- [0..100]};",
            "50 in s;",
            "old = s;",
            "s -= {50};",
            "s += 200;",
            "<50 in s, 200 in s, 50 in old, 200 in old, 99 in s>;",
        ]),
        "<false,true,true,false,true>"
    );
}

#[test]
fn a_concrete_pattern_follows_a_new_grammar() {
    let ask = "int f(E e) { switch (e) { case (E) `a`: return 1; case (E) `<E x>!`: return 2; default: return 3; } }";
    assert_eq!(
        run(&[
            "import ParseTree;",
            "syntax E = \"a\" | E \"!\";",
            ask,
            "before = <f([E] \"a\"), f([E] \"a!\")>;",
            "syntax E = \"b\";",
            ask,
            "<before, f([E] \"a\"), f([E] \"b!\"), f([E] \"b\")>;",
        ]),
        "<<1,2>,1,2,3>"
    );
}

#[test]
fn a_case_selects_a_concrete_tree_by_its_label() {
    assert_eq!(
        run(&[
            "import ParseTree;",
            "syntax E = letterA: \"a\" | letterB: \"b\";",
            "str f(value v) { switch (v) { case letterA(): return \"A\"; case letterB(): return \"B\"; case int _: return \"int\"; } return \"-\"; }",
            "int count(value v) { int n = 0; visit (v) { case letterB(): n += 1; } return n; }",
            "<f([E] \"a\"), f([E] \"b\"), f(3), f(\"a\"), count([[E] \"b\", [E] \"a\", [E] \"b\"])>;",
        ]),
        "<\"A\",\"B\",\"int\",\"-\",2>"
    );
}

#[test]
fn a_new_declaration_replaces_a_cached_lookup() {
    assert_eq!(
        run(&[
            "import List;",
            "a = size([1, 2]);",
            "data D = c(int n);",
            "int g(c(int n)) = n;",
            "b = g(c(5));",
            "data D = d(int n);",
            "int g(d(int n)) = -n;",
            "int size(int n) = n * 100;",
            "<a, b, g(c(5)), g(d(5)), size(2)>;",
        ]),
        "<2,5,5,-5,200>"
    );
}

#[test]
fn memoized_results_belong_to_equal_arguments() {
    assert_eq!(
        run(&[
            "int calls = 0;",
            "@memo int f(set[int] s, int n) { calls += 1; return n; }",
            "for (i <- [0..100]) { f({i, i + 1}, i); }",
            "for (i <- [0..100]) { f({i + 1, i}, i); }",
            "<calls, f({3, 4}, 3), f({3, 4}, 9), calls>;",
        ]),
        "<100,3,9,101>"
    );
}

#[test]
fn a_closure_appends_to_the_loop_that_made_it() {
    // The scope of the loop result stays until no closure refers to it.
    assert_eq!(
        run(&[
            "list[void()] kept = [];",
            "list[int] make() { return for (i <- [0..3]) { void() f = void() { append i * 10; }; f(); kept += [f]; } }",
            "r = make();",
            REUSE,
            "r;",
        ]),
        "[0,10,20]"
    );
    assert_eq!(
        run(&[
            "list[void()] kept = [];",
            "list[int] make() { return for (i <- [0..3]) { kept += [void() { append i; }]; } }",
            "r = make();",
            "xs = for (i <- [0..3]) { append i; }",
            "for (f <- kept) f();",
            "<r, xs>;",
        ]),
        "<[],[0,1,2]>"
    );
}

#[test]
fn long_lists_in_a_program_keep_their_order() {
    let statements: String = (0..300)
        .map(|i| format!("  xs += [{i}]; // {i}\n"))
        .collect();
    let cases: String = (0..100)
        .map(|i| format!("case {i}: return -{i};\n"))
        .collect();
    assert_eq!(
        run(&[
            &format!("list[int] f() {{ list[int] xs = [];\n{statements} return xs; }}"),
            &format!("int g(int n) {{ switch (n) {{ {cases} default: return n; }} }}"),
            "<f() == [0..300], g(7), g(99), g(100)>;",
        ]),
        "<true,-7,-99,100>"
    );
}

#[test]
fn a_location_counts_characters_and_not_bytes() {
    let mut session = Session::new();
    let result = session.evaluate("test:///0", "\"é€😀\" + missing;");
    let diagnostic = result.diagnostic.expect("The variable is not declared.");
    let location = diagnostic.location;
    assert_eq!((location.offset, location.length), (8, 7));
    assert_eq!((location.begin.line, location.begin.column), (1, 8));
}
