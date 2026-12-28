use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn callable_keys_retain_old_module_scopes_after_reload() {
    let mut s = Session::new();
    let source = "test:///Keyed.rsc";
    let mut modules = vec![ModuleSource {
        source: source.into(),
        code: "module Keyed\npublic int n=1;\nint get()=n;\ndata Token=token(int n);\n".into(),
    }];
    for (code, expected) in [
        ("map[value,int] saved=(get:7,token:9);", None),
        ("int() old=get;", None),
        ("Token(int) oldConstructor=token;", None),
        ("saved[get]==7 && saved[token]==9", Some("true")),
    ] {
        let actual = s
            .evaluate_workspace_with_interrupt("test:///keys", code, source, &modules, &|| false)
            .result;
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
        if let Some(expected) = expected {
            assert_eq!(actual.value.as_deref(), Some(expected));
        }
    }
    modules[0].code =
        "module Keyed\npublic int n=2;\nint get()=n;\ndata Token=token(int n);\n".into();
    for code in [
        "!(old==get) && saved[old]==7 && get notin saved && old()==1 && get()==2",
        "oldConstructor==token && saved[token]==9",
        "{old,get}=={get,old} && (old:1,get:2)[old]==1",
    ] {
        let actual = s
            .evaluate_workspace_with_interrupt("test:///keys", code, source, &modules, &|| false)
            .result;
        assert!(actual.diagnostic.is_none(), "{code}: {actual:?}");
        assert_eq!(actual.value.as_deref(), Some("true"), "{code}");
    }
}
#[test]
fn a_function_in_a_keyword_default_keeps_the_fields_of_its_value() {
    let mut session = rascal_wasm_interpreter::Session::new();
    let mut run = |code: &str| {
        let result = session.evaluate("test:///defaults", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        result.value
    };
    run("data D = d(int n, int m = n * 2, int() own = int() { return n + m; });");
    run("data D(int k = 7, int() common = int() { return k; });");
    run("functions = [d(n).own | n <- [1 .. 50]];");
    run("shared = [d(n).common | n <- [1 .. 50]];");
    // These defaults use the scopes that the first defaults do not keep.
    assert_eq!(
        run("(0 | it + d(n).m | n <- [1 .. 50]);").as_deref(),
        Some("2450")
    );
    assert_eq!(
        run("[f() | f <- functions] == [3 * n | n <- [1 .. 50]];").as_deref(),
        Some("true")
    );
    assert_eq!(run("{f() | f <- shared};").as_deref(), Some("{7}"));
}
