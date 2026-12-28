//! The constant defaults of keyword parameters, and what makes them invalid.
use rascal_wasm_interpreter::{ModuleSource, Session};

fn call(session: &mut Session, base: &str, user: &str, code: &str) -> Result<String, String> {
    let module = |name: &str, code: &str| ModuleSource {
        source: format!("workspace:///{name}.rsc"),
        code: format!("module {name}\n{code}"),
    };
    let modules = [module("Base", base), module("User", user)];
    let main = &modules[1].source;
    let result = session
        .evaluate_workspace_with_interrupt("test:///repl", code, main, &modules, &|| false)
        .result;
    match result.diagnostic {
        Some(diagnostic) => Err(diagnostic.kind.to_string()),
        None => Ok(result.value.unwrap_or_default()),
    }
}
const BASE: &str = "alias N = int;
data D = d(int n, N a = 1, str s = \"x\");
D make() = d(1);
";
const USER: &str = "import Base;
value read(D x) = <x.a, x.s>;
value twice(D x) = [read(x), read(x)];
value results() = [twice(d(1)), twice(make())];\n";
const CODE: &str = "results();";

/// The result for each pair of modules, twice in one session.
fn check(steps: &[(&str, &str, &str)]) {
    let mut session = Session::new();
    for (base, user, expected) in steps {
        for _ in 0..2 {
            let pair = format!("[{expected},{expected}]");
            let result = call(&mut session, base, user, CODE);
            assert_eq!(result, Ok(format!("[{pair},{pair}]")), "{base}{user}");
        }
    }
}

#[test]
fn an_edited_declaration_changes_the_default() {
    let base = BASE.replace("a = 1", "a = 2");
    check(&[
        (BASE, USER, "<1,\"x\">"),
        (&base, USER, "<2,\"x\">"),
        (BASE, USER, "<1,\"x\">"),
    ]);
}

#[test]
fn a_default_for_the_datatype_replaces_the_default_of_the_constructor() {
    let base = format!("{BASE}data D(str s = \"base\");\n");
    let user = format!("{USER}data D(int a = 7);\n");
    check(&[
        (BASE, USER, "<1,\"x\">"),
        (&base, USER, "<1,\"base\">"),
        (BASE, USER, "<1,\"x\">"),
        (BASE, &user, "<7,\"x\">"),
        (BASE, USER, "<1,\"x\">"),
    ]);
}

#[test]
fn an_edited_type_name_changes_the_check() {
    let base = BASE.replace("alias N = int", "alias N = str");
    let mut session = Session::new();
    let value = call(&mut session, BASE, USER, CODE);
    assert!(value.is_ok(), "{value:?}");
    for _ in 0..2 {
        let result = call(&mut session, &base, USER, CODE);
        assert_eq!(result, Err("UnexpectedType".into()));
    }
    assert_eq!(call(&mut session, BASE, USER, CODE), value);
}
