//! A pattern keeps its resolved form. A changed declaration or a bound name must replace it.
use rascal_wasm_interpreter::Session;

fn check(cases: &[(&str, Option<&str>)]) {
    let mut session = Session::new();
    for (code, expected) in cases {
        let result = session.evaluate("test:///pattern-resolution", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(*expected), "{code}");
        }
    }
}

#[test]
fn a_bound_name_changes_the_meaning_of_a_pattern() {
    check(&[
        (
            r"list[int] f(list[int] xs, bool bind) { r = []; for (i <- [0, 1]) { if (bind && i == 1) { y = 2; if ([*_, y, *_] := xs) r += 1; } else { if ([y, *_] := xs) r += y; } } return r; }",
            None,
        ),
        ("f([5, 2], true);", Some("[5,1]")),
        ("f([5, 3], true);", Some("[5]")),
        ("f([5, 3], false);", Some("[5,5]")),
        // The same pattern site first binds `x` and then compares it.
        (
            r"list[int] g(list[int] xs) { r = []; for (v <- xs) { if (x := v) r += x; } return r; }",
            None,
        ),
        ("g([1, 2]);", Some("[1,2]")),
        ("int x = 2;", None),
        ("[v | v <- [1, 2, 3], x := v];", Some("[2]")),
        ("x = 3;", None),
        ("[v | v <- [1, 2, 3], x := v];", Some("[3]")),
    ]);
}

#[test]
fn a_new_declaration_changes_the_meaning_of_a_pattern() {
    check(&[
        ("data A = a(int n);", None),
        ("int m(value v) { switch (v) { case a(int n): return n; case b(int n): return -n; default: return 0; } }", None),
        ("m(a(4));", Some("4")),
        (r#"m("b"(5));"#, Some("-5")),
        ("data B = b(int n);", None),
        ("m(b(6));", Some("-6")),
        ("m(a(4));", Some("4")),
        ("alias T = int;", None),
        ("bool t(value v) = T _ := v;", None),
        ("<t(1), t(\"s\")>;", Some("<true,false>")),
    ]);
}

#[test]
fn a_large_collection_is_checked_again_after_a_change() {
    check(&[
        ("value h(list[int] xs) = size(xs);", None),
        ("default value h(list[value] xs) = \"values\";", None),
        ("import List;", None),
        ("list[value] l = [i | i <- [0..20]];", None),
        ("h(l);", Some("20")),
        ("l += \"s\";", None),
        ("h(l);", Some("\"values\"")),
        ("l[20] = 20;", None),
        ("h(l);", Some("21")),
        ("l[3] = \"s\";", None),
        ("h(l);", Some("\"values\"")),
    ]);
}
