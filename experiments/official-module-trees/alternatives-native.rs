//! Record the reduced grouped alternative in the native reader and runtime.
use rascal_wasm_interpreter::{prepare_grammar_module, Session};

fn main() {
    let code = r#"lexical Digits = (("0" [0-9]) | "10");"#;
    let prepared = prepare_grammar_module(
        "test:///alternatives.rsc",
        format!("module Alternatives\n{code}"),
    );
    let mut session = Session::new();
    session.evaluate("test:///alternatives-repl", "import ParseTree;");
    let declaration = session.evaluate("test:///alternatives-repl", code);
    let result = session.evaluate("test:///alternatives-repl", "parse(#Digits,\"09\");");
    println!(
        "{}",
        serde_json::json!({
            "reader": prepared.err().map(|error| format!("{error:?}")),
            "declaration": declaration,
            "runtime": result,
            "scope": "Reduced grouped alternative. This probe does not produce an official Module tree."
        })
    );
}
