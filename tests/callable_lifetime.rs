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
