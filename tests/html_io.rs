use rascal_wasm_interpreter::Session;

#[test]
fn html_io_imports_and_reports_unavailable_operations() {
    let mut session = Session::new();
    let result = session.evaluate("test:///html-io", "import lang::html::IO;");
    assert!(result.diagnostic.is_none(), "{result:?}");

    for (name, arguments) in [
        ("readHTMLFile", "|memory:///unused.html|"),
        ("readHTMLString", "\"text\", trackOrigins=true"),
        ("writeHTMLString", "text(\"text\"), indentAmount=2"),
        ("writeHTMLFile", "|memory:///unused.html|, text(\"text\")"),
    ] {
        let result = session.evaluate("test:///html-io", &format!("{name}({arguments});"));
        let diagnostic = result.diagnostic.expect(name);
        assert_eq!(
            diagnostic.kind, "UnsupportedOperation",
            "{name}: {diagnostic:?}"
        );
        assert!(diagnostic
            .message
            .contains(&format!("lang::html::IO::{name}")));
        assert_eq!(diagnostic.location.source, "stdlib:///lang/html/IO.rsc");
    }
}
