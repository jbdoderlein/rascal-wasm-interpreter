//! The index of the alternatives of an overloaded function, and what makes it invalid.
use rascal_wasm_interpreter::{ModuleSource, Session};

fn run(session: &mut Session, code: &str) -> Option<String> {
    let result = session.evaluate("test:///dispatch", code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result.value
}
fn module(code: &str) -> ModuleSource {
    ModuleSource {
        source: "workspace:///M.rsc".into(),
        code: code.into(),
    }
}
fn call(session: &mut Session, module: &ModuleSource, code: &str) -> String {
    let modules = std::slice::from_ref(module);
    let result = session
        .evaluate_workspace_with_interrupt("test:///repl", code, &module.source, modules, &|| false)
        .result;
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result.value.unwrap()
}

const SHAPES: &str = "module M
import List;
data D = a(int n) | b(int n) | c(int n) | d();
str f(D x, int y) = \"two\";
default str f(value x) = \"default\";
str f(D x) = \"any\" when d() := x;
str f(int x) = \"int\";
str f(str x) = \"str\";
str f(a(1)) = \"a1\";
str f(a(int n)) = \"a<n>\" when n > 5;
str f(b(int n)) { if (n == 0) fail f; return \"b<n>\"; }
str f(D x, int y...) = \"more\" when size(y) != 1;
str once() = intercalate(\" \", [f(x) | x <- [a(1), a(2), a(7), b(0), b(3), c(1), d(), 4, \"s\", 1.5, [1]]]);
str some(int n) = intercalate(\" \", [once() | _ <- [0 .. n]]) + f(d(), 3) + f(d(), 3, 4) + f(\"k\"(1));
";

#[test]
fn a_repeated_call_gives_the_same_alternative() {
    let mut session = Session::new();
    let shapes = module(SHAPES);
    let once = "a1 more a7 more b3 more any int str default default";
    assert_eq!(
        call(&mut session, &shapes, "some(3);"),
        format!("\"{once} {once} {once}twomoredefault\"")
    );
}

#[test]
fn a_new_alternative_changes_the_selection() {
    let mut session = Session::new();
    for code in [
        "data D = a() | b() | c();",
        "str f(a()) = \"a\";",
        "str f(int _) = \"int\";",
        "str f(str _) = \"str\";",
        "str f(bool _) = \"bool\";",
        "str f(D _, int _) = \"two\";",
        "default str f(value _) = \"default\";",
    ] {
        run(&mut session, code);
    }
    assert_eq!(
        run(&mut session, "[f(x) | x <- [a(), b(), a(), b(), c()]];").as_deref(),
        Some("[\"a\",\"default\",\"a\",\"default\",\"default\"]")
    );
    run(&mut session, "str f(b()) = \"b\";");
    assert_eq!(
        run(&mut session, "[f(x) | x <- [a(), b(), a(), b(), c()]];").as_deref(),
        Some("[\"a\",\"b\",\"a\",\"b\",\"default\"]")
    );
}

#[test]
fn an_edited_module_changes_the_selection() {
    let mut session = Session::new();
    let old = module(SHAPES);
    let new = module(&SHAPES.replace("str f(a(1)) = \"a1\";\n", ""));
    for (source, expected) in [(&old, "[\"a1\",\"more\"]"), (&new, "[\"more\",\"more\"]")] {
        for _ in 0..2 {
            assert_eq!(call(&mut session, source, "[f(a(1)), f(a(2))];"), expected);
        }
    }
}

const TREES: &str = "module M
import ParseTree;
layout L = [\\ ]*;
syntax E = first: \"1\" | second: \"2\" | add: E \"+\" E | block: \"{\" E* items \"}\" | \"x\";
str f((E) `1`) = \"one\";
str f((E) `2`) = \"two\";
str f((E) `<E l> + <E r>`) = \"(<f(l)><f(r)>)\";
str f((E) `{<E* es>}`) = \"[<g(es)>]\";
str f(E e, int n) = \"no\";
default str f(E e) = \"other\";
str g(E+ es) = \"some\";
str g(int _) = \"int\";
str g(str _) = \"str\";
str g(bool _) = \"bool\";
str g(first()) = \"one\";
default str g(E* es) = \"none\";
str once() = \"<for (t <- [\"1\", \"2\", \"1+2\", \"{1}\", \"{}\", \"{2 x}\", \"x\", \"{}+x\"]) {><f(parse(#E, t))> <}>\";
str twice() = once() + once();
";

#[test]
fn a_concrete_pattern_selects_by_its_production() {
    let mut session = Session::new();
    let trees = module(TREES);
    let once = "one two (onetwo) [some] [none] [some] other ([none]other) ";
    assert_eq!(
        call(&mut session, &trees, "twice();"),
        format!("\"{once}{once}\"")
    );
}

#[test]
fn a_changed_grammar_changes_the_productions() {
    let mut session = Session::new();
    let old = module(TREES);
    // The alternatives stay, but each production is new.
    let new = module(
        &TREES
            .replace(
                "syntax E = first: \"1\"",
                "syntax E = @Foldable changed: \"1\"",
            )
            .replace("| \"x\";", "| \"x\" | \"y\";")
            .replace("str g(first())", "str g(changed())"),
    );
    let once = "one two (onetwo) [some] [none] [some] other ([none]other) ";
    for source in [&old, &new, &old] {
        assert_eq!(
            call(&mut session, source, "twice();"),
            format!("\"{once}{once}\"")
        );
    }
}

#[test]
fn each_call_of_a_function_has_its_own_nested_alternatives() {
    let mut session = Session::new();
    let nested = module(
        "module M
data D = a() | b();
int outer(int n) {
  int f(a()) = n;
  int f(b()) = -n;
  int f(int _) = 0;
  int f(str _) = 0;
  int f(bool _) = 0;
  return f(a()) * 10 + f(b());
}
list[int] once() = [outer(n) | n <- [1 .. 400]];
bool same() = once() == [9 * n | n <- [1 .. 400]];
",
    );
    assert_eq!(call(&mut session, &nested, "same();"), "true");
}
