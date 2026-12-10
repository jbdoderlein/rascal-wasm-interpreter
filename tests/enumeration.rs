use rascal_wasm_interpreter::Session;
use std::cell::Cell;

fn value(session: &mut Session, code: &str, expected: &str) {
    let result = session.evaluate("test:///enumeration", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    assert_eq!(
        result.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}

#[test]
fn boolean_enumerators_search_collection_and_pattern_alternatives() {
    let mut session = Session::new();
    // Backtracking.rsc: testSimple1, testSimple2, and1, and2.
    for code in [
        "int i <- [1,4] && int k := i && k >= 4;",
        "int i <- [1,4] && int j <- [2,1] && int k := i+j && k >= 5;",
        "int i <- [0,1] && [\"a\",\"b\"][i] == \"a\";",
        "int i <- [0,1] && [\"a\",\"b\"][i] == \"b\";",
        "([*int a,int x,*int b] <- [[1,2],[3]]) && x == 2 && a == [1] && b == [];",
        "({int x,*int rest} <- [{1,2}]) && x == 2 && rest == {1};",
        "(int x <- {1,2}) && x == 2;",
        "(int x <- (1:10,2:20)) && x == 2;",
        "(int x <- [\"skip\",2]) && x == 2;",
        "((int x <- [1,2]) && x == 9) || ((int y <- [3,4]) && y == 4);",
        "!(int x <- []);",
        "!((int x <- [1,2]) && x > 2);",
        "false ==> (int x <- []);",
    ] {
        value(&mut session, code, "true");
    }
    for code in [
        "int x <- [];",
        "(int x <- [1,2]) && x == 3;",
        "!(int x <- [1]);",
        "true ==> (int x <- []);",
    ] {
        value(&mut session, code, "false");
    }
}

#[test]
fn salix_class_attribute_test_is_an_expression() {
    let mut session = Session::new();
    value(&mut session, "data Attr = attr(str name,str text);", "void");
    value(
        &mut session,
        "str classOf(list[Attr] attrs) = (attr(\"class\",_) <- attrs) ? \"present\" : \"absent\";",
        "str classOf(list[Attr]);",
    );
    value(
        &mut session,
        "classOf([attr(\"id\",\"x\"),attr(\"class\",\"a\")]);",
        "\"present\"",
    );
    value(&mut session, "classOf([attr(\"id\",\"x\")]);", "\"absent\"");
}

#[test]
fn quantifiers_preserve_the_final_rejected_continuation() {
    let mut session = Session::new();
    for (code, expected) in [
        ("all((_ <- []));", "false"),
        ("any((_ <- []));", "false"),
        ("all((int x <- [1,2]));", "true"),
        ("all(([int x] <- [[1],[2]]));", "false"),
        ("all((1 <- [2,1]));", "true"),
        ("all((1 <- [1,2]));", "false"),
        ("all((int x <- [1,2]) && x > 0);", "true"),
        ("all((int x <- [1,2]) && x == 2);", "true"),
        ("all((int x <- [1,2]) && x == 1);", "false"),
        ("all((1 <- [2,1]) && true);", "true"),
        ("all((1 <- [1,2]) || false);", "false"),
        ("any((int x <- [1,2]) && x == 2);", "true"),
        ("any(([int x] <- [[1],[2]]) && x == 2);", "true"),
        ("[x | (int x <- [1,2]) && x > 1];", "[2]"),
        ("(0 | it+x | (int x <- [1,2]) && true);", "3"),
    ] {
        value(&mut session, code, expected);
    }
}

#[test]
fn enumerator_guards_retry_and_control_transfers_restore_scopes() {
    let mut session = Session::new();
    value(
        &mut session,
        "int selected(int n) = x when (int x <- [1,2]) && x == n;",
        "int selected(int);",
    );
    value(&mut session, "selected(2);", "2");
    value(&mut session, "(int(){choice: if((int x <- [1,2,3]) && true){if(x<3) fail choice;return x;}return 0;})();", "3");
    value(
        &mut session,
        "for((int x <- [1,2,3]) && true){if(x==2) continue;append x;}",
        "[1,3]",
    );
    value(
        &mut session,
        "for((int x <- [1,2,3]) && true){append x;break;}",
        "[1]",
    );
    value(&mut session, "int() captured=int(){return 0;};", "int ();");
    value(
        &mut session,
        "(int x <- [7]) && {captured=int(){return x;};true;};",
        "true",
    );
    value(&mut session, "captured();", "7");
    assert_eq!(
        session
            .evaluate("test:///enumeration", "x;")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredVariable"
    );
}

#[test]
fn enumeration_errors_keep_source_locations_and_session_state() {
    let mut session = Session::new();
    for (code, kind) in [
        ("int x <- 1;", "NotEnumerable"),
        ("str x <- [1];", "UnexpectedType"),
        (
            "(int(){bool b=(int x <- [7]);return x;})();",
            "UndeclaredVariable",
        ),
        ("(int x <- [7]) ? x : 0;", "UndeclaredVariable"),
    ] {
        let diagnostic = session
            .evaluate("test:///enumeration-error", code)
            .diagnostic
            .unwrap();
        assert_eq!(diagnostic.kind, kind, "{code}");
        let reference_span = match code {
            "int x <- 1;" => Some((9, 1)),
            "str x <- [1];" => Some((10, 1)),
            "(int(){bool b=(int x <- [7]);return x;})();" => Some((36, 1)),
            "(int x <- [7]) ? x : 0;" => Some((17, 1)),
            _ => None,
        };
        if let Some(expected) = reference_span {
            assert_eq!(
                (diagnostic.location.offset, diagnostic.location.length),
                expected,
                "{code}"
            );
        }
        assert_eq!(diagnostic.location.source, "test:///enumeration-error");
        assert!(diagnostic.location.length > 0, "{code}");
        assert!(
            diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
            "{code}"
        );
        value(&mut session, "1+1;", "2");
    }
    // Pinned JVM: EquivalenceResult accepts enumerator operands.
    value(&mut session, "(int x <- [1]) <==> true;", "true");
    value(&mut session, "(int x <- []) <==> true;", "false");
    value(&mut session, "(int x <- []) <==> false;", "true");
    // TupleElementIterator enumerates tuple fields (experiments/dramb-gaps enum-tuple-statement).
    value(&mut session, "_ <- <1,2>;", "true");
    value(&mut session, "value items=[1];", "[1]");
    assert_eq!(
        session
            .evaluate("test:///enumeration-error", "int x <- items;")
            .diagnostic
            .unwrap()
            .kind,
        "NotEnumerable"
    );
}

#[test]
fn interrupted_enumerator_search_keeps_writes_and_restores_scopes() {
    let mut session = Session::new();
    value(&mut session, "int count=0;", "0");
    value(&mut session, "bool spin=false;", "false");
    value(
        &mut session,
        "bool guard(){count+=1;while(spin){count+=0;}return true;}",
        "bool guard();",
    );
    let code = "([*int a,*int b] <- [[1,2]]) && guard();";
    let baseline = Cell::new(0);
    let completed = session.evaluate_with_interrupt("test:///enumeration-interrupt", code, &|| {
        baseline.set(baseline.get() + 1);
        false
    });
    assert!(completed.diagnostic.is_none(), "{completed:?}");
    value(&mut session, "count=0;", "0");
    value(&mut session, "spin=true;", "true");
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///enumeration-interrupt", code, &|| {
        polls.set(polls.get() + 1);
        polls.get() > baseline.get() + 5_000
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    value(&mut session, "count;", "1");
    for name in ["a;", "b;"] {
        assert_eq!(
            session
                .evaluate("test:///enumeration", name)
                .diagnostic
                .unwrap()
                .kind,
            "UndeclaredVariable"
        );
    }
    value(&mut session, "(int x <- [1,2]) && x == 2;", "true");
}

#[test]
fn enumerator_pattern_search_checks_interruption_between_results() {
    let mut session = Session::new();
    assert!(session
        .evaluate(
            "test:///enumeration",
            "set[int] many={0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19};"
        )
        .diagnostic
        .is_none());
    value(&mut session, "int emitted=0;", "0");
    value(
        &mut session,
        "bool seen(){emitted+=1;return true;}",
        "bool seen();",
    );
    let polls = Cell::new(0);
    let result = session.evaluate_with_interrupt(
        "test:///enumeration-search-interrupt",
        "({*int a,*int b} <- [many]) && seen() && false;",
        &|| {
            polls.set(polls.get() + 1);
            polls.get() > 40_000
        },
    );
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    value(&mut session, "emitted>0;", "true");
    value(&mut session, "(int x <- [1,2]) && x == 2;", "true");
}
