use rascal_wasm_interpreter::Session;
fn ok(session: &mut Session, code: &str) -> Option<String> {
    let result = session.evaluate("test:///concrete", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result.value
}
fn session() -> Session {
    let mut s = Session::new();
    for code in [
        "import ParseTree;",
        "layout WS=[\\ \\t\\n]*;",
        "lexical Digits=[0-9]+;",
        "syntax Expr=number: Digits digits;",
        "syntax Block=block: \"{\" Expr* children \"}\";",
    ] {
        ok(&mut s, code);
    }
    s
}
#[test]
fn quotations_match_typed_holes_and_keep_tree_fields() {
    let mut s = session();
    ok(&mut s, "Expr e=(Expr)`123`;");
    assert_eq!(ok(&mut s, "\"<e.digits>\";"), Some("\"123\"".into()));
    assert_eq!(
        ok(&mut s, "(Expr)`<Digits n>` := e && \"<n>\"==\"123\";"),
        Some("true".into())
    );
    assert_eq!(ok(&mut s, "e is number;"), Some("true".into()));
    assert_eq!(ok(&mut s, "e has digits;"), Some("true".into()));
    ok(&mut s, "Digits d=e.digits;");
    assert_eq!(
        ok(&mut s, "\"<(Expr)`<Digits d>`>\";"),
        Some("\"123\"".into())
    );
}
#[test]
fn syntax_list_captures_enumerate_tree_elements() {
    let mut s = session();
    ok(&mut s, "Block b=(Block)`{1 2 3}`;");
    assert_eq!(
        ok(
            &mut s,
            "(Block)`{<Expr* xs>}` := b && [\"<x>\" | Expr x <- xs]==[\"1\",\"2\",\"3\"];"
        ),
        Some("true".into())
    );
    assert_eq!(
        ok(&mut s, "[\"<x>\" | /Expr x := b]==[\"1\",\"2\",\"3\"];"),
        Some("true".into())
    );
}

#[test]
fn concrete_equality_skips_layout_but_collection_keys_keep_it() {
    let mut s = session();
    ok(&mut s, "syntax Pair=pair: \"a\" \"b\";");
    ok(&mut s, "Pair p=parse(#Pair,\"a b\");");
    ok(&mut s, "Pair q=parse(#Pair,\"a\\nb\");");
    // Different source lines remain part of the tree's keyword parameters.
    assert_eq!(ok(&mut s, "p==q;"), Some("false".into()));
    ok(&mut s, "Pair r=parse(#Pair,\"a\\tb\");");
    assert_eq!(ok(&mut s, "p==r;"), Some("true".into()));
    assert_eq!(ok(&mut s, "p in {r};"), Some("false".into()));
}
