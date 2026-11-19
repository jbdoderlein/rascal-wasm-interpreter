use rascal_wasm_interpreter::Session;

fn value(session: &mut Session, code: &str, expected: &str) {
    let actual = session.evaluate("test:///call-types", code);
    assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    assert_eq!(
        actual.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}
#[test]
fn borrowed_fixed_arguments_and_packed_varargs_keep_generic_types() {
    let mut session = Session::new();
    for code in [
        "&T choose(&T left,&T right)=left;",
        "&T forward(&T x)=choose(x,x);",
        "list[&T] gather(&T xs...)=xs;",
        "data Box[&T]=box(&T item);",
        "Box[&T] wrap(&T x)=box(forward(x));",
    ] {
        let actual = session.evaluate("test:///call-types", code);
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    value(&mut session, "forward([1,2]);", "[1,2]");
    value(&mut session, "forward(\"text\");", "\"text\"");
    value(&mut session, "wrap([1,2]).item;", "[1,2]");
    value(&mut session, "gather();", "[]");
    value(&mut session, "gather(1,2,3);", "[1,2,3]");
    value(&mut session, "gather([1,2,3]);", "[1,2,3]");
    let declaration = session.evaluate(
        "test:///call-types",
        "int requireInt(){return choose(1,0.5);}",
    );
    assert!(declaration.diagnostic.is_none(), "{declaration:?}");
    let error = session
        .evaluate("test:///call-types", "requireInt();")
        .diagnostic
        .unwrap();
    assert_eq!(error.kind, "UnexpectedType");
    assert_eq!(error.location.source, "test:///call-types");
}

#[test]
fn borrowed_callable_checks_preserve_overlap_and_tuple_signatures() {
    let mut session = Session::new();
    for code in [
        "int broad(value x)=7;",
        "int invoke(int (int) f)=f(3);",
        "void exact(tuple[int,str] x){return;}",
        "bool accepts(void (tuple[int,str]) f)=true;",
    ] {
        let actual = session.evaluate("test:///call-types", code);
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    value(&mut session, "invoke(broad);", "7");
    value(&mut session, "accepts(exact);", "true");
}

#[test]
fn borrowed_generic_calls_keep_nested_overload_normalization() {
    let mut session = Session::new();
    for code in [
        "int mixed(int x)=x+1;",
        "str mixed(str x)=x;",
        "&T echo(&T x)=x;",
        "list[&T] gather(&T xs...)=xs;",
    ] {
        let actual = session.evaluate("test:///call-types", code);
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    value(&mut session, "echo([mixed])[0](3);", "4");
    value(&mut session, "gather([mixed])[0](\"text\");", "\"text\"");
}
