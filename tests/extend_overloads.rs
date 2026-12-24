//! `extend` keeps all constructors and functions that share a name. The
//! expected results come from the pinned interpreter at revision 01991b1c25.

use rascal_wasm_interpreter::{ModuleSource, Session};

/// Import `Top` from the given modules and give the value of `g()`.
fn run(modules: &[(&str, &str)]) -> String {
    let modules: Vec<_> = [("Main", "")]
        .iter()
        .chain(modules)
        .map(|(name, body)| ModuleSource {
            source: format!("test:///{name}.rsc"),
            code: format!("module {name}\n{body}"),
        })
        .collect();
    let mut session = Session::new();
    let mut value = String::new();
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
        value = result.value.unwrap_or_default();
    }
    value
}

const DATA: &str = "data P = group(int a, str b) | leaf();\n";
const FUNCTIONS: &str = "import Base;\n\
    private P group(int n, \"none\", P p) = p;\n\
    public P g() = group(1, \"none\", leaf());\n";

#[test]
fn a_later_extended_constructor_keeps_the_earlier_functions() {
    assert_eq!(
        run(&[
            ("Base", DATA),
            ("Syn", FUNCTIONS),
            ("Top", "extend Syn;\nextend Base;\n"),
        ]),
        "leaf()"
    );
    assert_eq!(
        run(&[
            ("Base", DATA),
            ("Syn", FUNCTIONS),
            ("Mid", "extend Base;\n"),
            ("Top", "extend Syn;\nextend Mid;\n"),
        ]),
        "leaf()"
    );
}

#[test]
fn a_later_extended_function_keeps_the_earlier_constructor() {
    assert_eq!(
        run(&[
            ("Base", "data P = f(int n);\n"),
            ("Fun", "int f(str s) = 7;\n"),
            (
                "Top",
                "extend Base;\nextend Fun;\npublic str g() = \"<f(1)> <f(\"a\")>\";\n"
            ),
        ]),
        "\"f(1) 7\""
    );
}

#[test]
fn extended_constructors_of_different_datatypes_stay_overloaded() {
    assert_eq!(
        run(&[
            ("Base", "data P = f(int n);\n"),
            ("Other", "data Q = f(str s);\n"),
            (
                "Top",
                "extend Base;\nextend Other;\npublic str g() = \"<f(1)> <f(\"a\")>\";\n"
            ),
        ]),
        "\"f(1) f(\\\"a\\\")\""
    );
}

#[test]
fn a_reexported_content_name_keeps_the_collection_function() {
    let services = ("Services", "extend Content;\n");
    let chars = (
        "Chars",
        "import List;\npublic int first(list[int] l) = head(l);\n",
    );
    assert_eq!(
        run(&[
            services,
            chars,
            (
                "Top",
                "import Services;\nextend Chars;\npublic int g() = first([1]);\n"
            ),
        ]),
        "1"
    );
    assert_eq!(
        run(&[
            services,
            (
                "Top",
                "import Services;\nimport List;\npublic list[int] g() = delete([1,2], 0);\n"
            ),
        ]),
        "[2]"
    );
    assert_eq!(
        run(&[
            services,
            (
                "Top",
                "import Services;\npublic Request g() = head(\"/a\");\n"
            ),
        ]),
        "head(\"/a\")"
    );
}
