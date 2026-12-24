//! util::Reflective::getFingerprint. The expected numbers come from
//! `ToplevelType.getFingerprint` at reference revision 01991b1c25 with
//! Vallang 1.1.2.

use rascal_wasm_interpreter::Session;

fn session() -> Session {
    let mut session = Session::new();
    for (i, command) in ["import util::Reflective;", "data T = leaf(int n) | nil();"]
        .iter()
        .enumerate()
    {
        let result = session.evaluate(&format!("test:///setup{i}"), command);
        assert!(result.diagnostic.is_none(), "{:?}", result.diagnostic);
    }
    session
}

fn value(session: &mut Session, code: &str) -> String {
    let result = session.evaluate("test:///case", code);
    assert!(
        result.diagnostic.is_none(),
        "{code}: {:?}",
        result.diagnostic
    );
    result.value.unwrap()
}

#[test]
fn fingerprints_match_the_pinned_hash_codes() {
    let cases = [
        ("\"\"", 0),
        ("\"leaf\"", 3317598),
        ("\"é\"", 233),
        ("\"😀\"", 1772899),
        ("\"set\"", 113762),
        ("true", 1),
        ("false", 2),
        ("0", 1132602332),
        ("1", -407800795),
        ("-1", -959764148),
        ("128", 746010551),
        ("2147483647", -1602755532),
        ("2147483648", -2147483648),
        ("-2147483648", 489594500),
        ("-2147483649", 2147483647),
        ("123456789012345678901234567890", 1915528825),
        ("-123456789012345678901234567890", -1915528825),
        ("0.0", 0),
        ("1.0", 1072693248),
        ("1.5", 1073217536),
        ("-1.5", -1074266112),
        ("3.14159265358979323846", 340593891),
        ("1.0E10", 1644339295),
        ("1r2", 161784459),
        ("-3r4", 597520818),
        ("2r1", -81293745),
        ("0r", 1132602332),
        ("[]", 3322014),
        ("[1]", 3322014),
        ("{1}", 113762),
        ("()", 107868),
        ("<1,2>", 1771601024),
        ("\"f\"(1,2)", 1632),
        ("leaf(1)", 26540784),
        ("nil()", 436292),
    ];
    let mut session = session();
    for (input, expected) in cases {
        assert_eq!(
            value(&mut session, &format!("getFingerprint({input}, false);")),
            expected.to_string(),
            "{input}"
        );
    }
    // The arity form shifts by two more than the arity, as Java int does.
    assert_eq!(
        value(&mut session, "getFingerprint(\"leaf\", 1, false);"),
        (3317598_i32 << 3).to_string()
    );
    assert_eq!(
        value(&mut session, "getFingerprint(\"tuple\", 2, false);"),
        (110725064_i32 << 4).to_string()
    );
}

#[test]
fn an_unsupported_value_gives_an_explicit_error() {
    let mut session = session();
    let result = session.evaluate("test:///case", "getFingerprint(|file:///a|, false);");
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
}
