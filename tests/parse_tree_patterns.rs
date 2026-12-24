//! A constructor pattern matches a parse tree by its production label and its
//! arguments without layout and literals (NodePattern with TreeAsNode). The
//! expected results come from the pinned interpreter at revision 01991b1c25.

use rascal_wasm_interpreter::{ModuleSource, Session};

const TOP: &str = r#"module Top
import ParseTree;
layout WS = [\ ]* !>> [\ ];
syntax A = \left: "left" | \right: "right" | nonAssociative: "non-assoc";
syntax M = associativity: A a | \bracket: "bracket";
syntax Wrapped = wrap: A a;
str f(M m) {
  switch (m) {
    case \associativity(\left()): return "L";
    case \associativity(\right()): return "R";
    case \bracket(): return "B";
  }
  return "none";
}
str h(\associativity(\left())) = "L";
default str h(M _) = "none";
public str g() = f([M] "left") + f([M] "right") + f([M] "bracket") + h([M] "left") + h([M] "bracket");
public str k() = (associativity(\left()) := [M] "left") ? "y" : "n";
data Other = wrap(int x);
public bool a() { value t = [Wrapped] "left"; return !wrap(2) := t; }
"#;

#[test]
fn constructor_patterns_match_labelled_parse_trees() {
    let modules = [
        ModuleSource {
            source: "test:///Main.rsc".into(),
            code: "module Main".into(),
        },
        ModuleSource {
            source: "test:///Top.rsc".into(),
            code: TOP.into(),
        },
    ];
    let mut session = Session::new();
    for (i, (code, expected)) in [
        ("import Top;", None),
        ("g();", Some("\"LRBLnone\"")),
        ("k();", Some("\"y\"")),
        ("a();", Some("true")),
    ]
    .into_iter()
    .enumerate()
    {
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl{i}"),
                code,
                "test:///Main.rsc",
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{:?}", result.diagnostic);
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(expected), "{code}");
        }
    }
}

#[test]
fn a_tree_from_a_binary_file_keeps_its_declared_keyword_fields() {
    let modules = [
        ("Main", ""),
        (
            "Reader",
            "import ValueIO;\npublic value r() = readBinaryValueFile(#value, |memory:///t.bin|);\n",
        ),
        (
            "Top",
            r#"import ParseTree;
import ValueIO;
import Reader;
lexical Id = [a-z]+;
public str g() {
  writeBinaryValueFile(|memory:///t.bin|, [Id] "ab");
  if (Tree t := r()) return "<t.src?> <t.src.offset> <t.src.length>";
  return "no match";
}
"#,
        ),
    ]
    .map(|(name, body)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: format!("module {name}\n{body}"),
    });
    let mut session = Session::new();
    let mut value = None;
    for (i, code) in ["import Top;", "g();"].iter().enumerate() {
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl{i}"),
                code,
                "test:///Main.rsc",
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{:?}", result.diagnostic);
        value = result.value;
    }
    assert_eq!(value.as_deref(), Some("\"true 0 2\""));
}
