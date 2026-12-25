//! A captured concrete list keeps the declared kind of its element symbol.
//! The pinned JVM gave the expected results (Tree.MetaVariable).
use rascal_wasm_interpreter::{ModuleSource, Session};

const GRAMMAR: &str = r#"module Grammar
lexical Rx = ![/ \< \> \\] | "\<" Nm "\>";
lexical Nm = [a-z]+;
lexical Lit = "/" Rx* "/" ;
lexical Lp = "(" Rx+ ")" ;
layout W = [\ ]*;
"#;
const MAIN: &str = r#"module Main
import Grammar;
import ParseTree;
value star() { if ((Lit)`/<Rx* r>/` := parse(#Lit, "/a\<b\>/")) return r.prod; return "no"; }
value plus() { if ((Lp)`(<Rx+ r>)` := parse(#Lp, "(a)")) return r.prod; return "no"; }
value cases() {
  switch (parse(#Lit, "/a\<b\>/")) { case (Lit)`/<Rx* r>/`: return r.prod.def; }
  return "no";
}
value parameter((Lit)`/<Rx* r>/`) = r.prod.def;
value call() = parameter(parse(#Lit, "/a\<b\>/"));
"#;

#[test]
fn a_captured_lexical_list_has_a_lexical_element() {
    let modules = [("Grammar", GRAMMAR), ("Main", MAIN)].map(|(name, code)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: code.into(),
    });
    for (code, expected) in [
        ("star();", r#"regular(\iter-star(lex("Rx")))"#),
        ("plus();", r#"regular(iter(lex("Rx")))"#),
        ("cases();", r#"\iter-star(lex("Rx"))"#),
        ("call();", r#"\iter-star(lex("Rx"))"#),
    ] {
        let result = Session::new()
            .evaluate_workspace_with_interrupt(
                "test:///command",
                code,
                "test:///Main.rsc",
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{:?}", result.diagnostic);
        assert_eq!(result.value.as_deref(), Some(expected), "{code}");
    }
}
