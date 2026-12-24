//! A repetition builds O(n) parse nodes. With right-recursive helper rules,
//! one token of 20,000 characters needed about 200 million nodes, and a list of
//! 4,000 items needed 3.5 GB.

use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn long_tokens_and_lists_parse_in_linear_memory() {
    let modules = [
        ("Main", String::new()),
        (
            "Top",
            "layout WS = [\\ ]* !>> [\\ ];\nlexical Word = [a-z]* !>> [a-z];\nsyntax Words = {Word \",\"}+ words;\n\
             public str g(str s) = \"<[Words] s>\";\n"
                .into(),
        ),
    ]
    .map(|(name, body)| ModuleSource {
        source: format!("test:///{name}.rsc"),
        code: format!("module {name}\n{body}"),
    });
    let token = "a".repeat(20_000);
    let list = vec!["a"; 2_000].join(",");
    let mut session = Session::new();
    for (i, (code, expected)) in [
        ("import Top;".to_string(), None),
        (format!("g(\"{token}\") == \"{token}\";"), Some("true")),
        (format!("g(\"{list}\") == \"{list}\";"), Some("true")),
    ]
    .into_iter()
    .enumerate()
    {
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl{i}"),
                &code,
                "test:///Main.rsc",
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{:?}", result.diagnostic);
        if let Some(expected) = expected {
            assert_eq!(result.value.as_deref(), Some(expected));
        }
    }
}
