use rascal_wasm_interpreter::{ModuleSource, Session};

fn value(session: &mut Session, code: &str, expected: &str) {
    let actual = session.evaluate("test:///callable", code);
    assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    assert_eq!(
        actual.value.as_deref().unwrap_or("void"),
        expected,
        "{code}"
    );
}

#[test]
fn syntax_scope_and_collection_keys_determine_callable_identity() {
    let mut s = Session::new();
    for code in [
        "int f(int n)=n+1;",
        "int(int) first=int(int n){return n+1;};",
        "int(int) same=int ( int n ) { /* layout */ return n + 1; };",
        "int(int) different=int(int m){return m+1;};",
        "int(int) bracketed=int(int n){return (n+1);};",
        "int(int) make(int n)=int(int x){return n+x;};",
        "int(int) a=make(3);",
        "int(int) b=make(3);",
    ] {
        let actual = s.evaluate("test:///definition", code);
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
    }
    for code in [
        "f==f",
        "!(first==same)",
        "first!=different",
        "first!=bracketed",
        "a!=b",
        "[first]==[same]",
        "{first,same}=={first}",
        "(first:7)[same]==7",
        "([f,first]:9)[[f,same]]==9",
        "first!=1",
        "first!=f",
    ] {
        value(&mut s, code, "true");
    }
    let unsupported = s.evaluate("test:///callable", "1!=first;");
    let diagnostic = unsupported.diagnostic.unwrap();
    assert_eq!(diagnostic.kind, "UnsupportedOperation");
    assert_eq!(
        (diagnostic.location.offset, diagnostic.location.length),
        (3, 5)
    );
    value(&mut s, "int captured=2;", "2");
    value(&mut s, "int() read=int(){return captured;};", "int ();");
    value(&mut s, "map[value,int] handlers=(read:1);", "(int ();:1)");
    value(&mut s, "captured=9;", "9");
    value(&mut s, "handlers[read]==1 && read()==9", "true");
}

#[test]
fn salix_partial_cache_reuses_handlers_and_retains_captures() {
    let mut s = Session::new();
    let modules = [ModuleSource {
        source: "test:///SalixEncoding.rsc".into(),
        code: include_str!("../experiments/salix-encoding/SalixEncoding.rsc").into(),
    }];
    for (code, expected) in [
        ("int add(int n,int x)=n+x;", "int add(int, int);"),
        ("switchTo(\"counter\");", "void"),
        ("int(int) first=partial(add,3);", "int (int);"),
        ("int(int) same=partial(add,3);", "int (int);"),
        ("int(int) other=partial(add,4);", "int (int);"),
        (
            "first==same && !(first==other) && first(7)==10 && other(7)==11",
            "true",
        ),
        ("switchFrom(\"counter\");", "void"),
        ("switchTo(\"other\");", "void"),
        ("int(int) isolated=partial(add,3);", "int (int);"),
        ("!(isolated==first)", "true"),
        ("switchFrom(\"other\");", "void"),
        ("switchTo(\"counter\");", "void"),
        ("partial(add,3)==first && partial(add,4)==other", "true"),
    ] {
        let actual = s
            .evaluate_workspace_with_interrupt(
                "test:///encoding",
                code,
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
        assert_eq!(
            actual.value.as_deref().unwrap_or("void"),
            expected,
            "{code}"
        );
    }
}

#[test]
fn unsupported_callable_comparisons_report_explicit_errors() {
    let mut s = Session::new();
    value(&mut s, "int overloaded(int n)=n;", "int overloaded(int);");
    let declaration = s.evaluate("test:///overload", "str overloaded(str n)=n;");
    assert!(declaration.diagnostic.is_none(), "{declaration:?}");
    value(&mut s, "overloaded==overloaded", "true");
    for code in ["[overloaded]==[overloaded]", "(overloaded:1)[overloaded]"] {
        let actual = s.evaluate("test:///overload", code);
        let diagnostic = actual.diagnostic.unwrap();
        assert_eq!(
            diagnostic.kind, "UnsupportedOperation",
            "{code}: {diagnostic:?}"
        );
        assert_eq!(diagnostic.location.source, "test:///overload");
        assert!(diagnostic.location.length > 0);
    }
    value(&mut s, "import List;", "void");
    let actual = s.evaluate("test:///native", "size==size");
    assert_eq!(actual.diagnostic.unwrap().kind, "UnsupportedOperation");
    value(&mut s, "1+1", "2");
}
