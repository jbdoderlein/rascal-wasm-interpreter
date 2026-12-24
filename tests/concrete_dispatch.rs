//! Function dispatch by constructor name when the argument is a concrete tree.
use rascal_wasm_interpreter::Session;

#[test]
fn an_abstract_pattern_selects_a_concrete_tree_by_its_production_label() {
    let mut session = Session::new();
    let mut run = |code: &str| {
        let result = session.evaluate("test:///dispatch", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        result.value
    };
    run("import ParseTree;");
    run("syntax E = letterA: \"a\" | letterB: \"b\";");
    run("str f(letterA()) = \"one\";");
    run("str f(letterB()) = \"two\";");
    run("default str f(value _) = \"other\";");
    assert_eq!(run("f([E] \"a\");").as_deref(), Some("\"one\""));
    assert_eq!(run("f([E] \"b\");").as_deref(), Some("\"two\""));
    assert_eq!(run("f(1);").as_deref(), Some("\"other\""));
}
