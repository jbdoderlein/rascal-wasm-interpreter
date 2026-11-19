use rascal_wasm_interpreter::{Evaluation, Session};
use serde_json::Value;

fn evaluate(session: &mut Session, code: &str) -> Evaluation {
    session.evaluate("test:///content", code)
}
fn success(session: &mut Session, code: &str) -> Evaluation {
    let result = evaluate(session, code);
    assert!(result.diagnostic.is_none(), "{code}: {result:?}");
    result
}
fn imported() -> Session {
    let mut session = Session::new();
    success(&mut session, "import Content;");
    session
}

#[test]
fn static_content_matches_the_pinned_jvm() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../experiments/reference/content-cases.json")).unwrap();
    let results: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/content-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), results.len());
    let mut session = Session::new();
    for (case, expected) in cases.iter().zip(results.iter()) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(case["referenceRevision"], expected["referenceRevision"]);
        assert_eq!(expected["passed"], true, "{expected}");
        let actual = success(&mut session, case["command"].as_str().unwrap());
        assert_eq!(
            actual.value.as_deref().unwrap_or("void"),
            expected["actual"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn optional_display_has_owned_strings_and_the_agreed_json_schema() {
    let mut session = imported();
    for (code, mime, text) in [
        (r#"html("hello")"#, "text/html", "hello"),
        (r#"plainText("hello")"#, "text/plain", "hello"),
        (
            r#"content(response(notFound(), "missing"))"#,
            "text/plain",
            "missing",
        ),
    ] {
        let result = success(&mut session, code);
        let json = serde_json::to_value(&result).unwrap();
        if cfg!(feature = "browser-content") {
            assert_eq!(
                json["display"],
                serde_json::json!({"mimeType": mime, "content": text})
            );
        } else {
            assert!(json.get("display").is_none());
            assert!(result.display.is_none());
        }
        session.reset();
        if let Some(display) = result.display {
            assert_eq!(display.content, text);
        }
        success(&mut session, "import Content;");
    }
    for code in [
        r#""\<b\>ordinary\</b\>""#,
        r#"response("hello")"#,
        r#"[html("hello")]"#,
        r#"content(response(ok(), "application/json", (), "{}"))"#,
    ] {
        let result = success(&mut session, code);
        assert!(result.display.is_none(), "{result:?}");
        assert!(serde_json::to_value(result)
            .unwrap()
            .get("display")
            .is_none());
    }
}

#[test]
fn stored_content_keeps_field_types_and_survives_interruption() {
    let mut session = imported();
    success(&mut session, r#"Content c = html("saved");"#);
    success(&mut session, "Response r = c.response;");
    success(&mut session, "Status s = r.status;");
    success(&mut session, "map[str,str] h = r.header;");
    success(
        &mut session,
        r#"Content make(str text) { for (i <- [1,2]) { if (i == 2) return html(text); } return plainText(""); }"#,
    );
    let result = success(&mut session, r#"make("loop")"#);
    assert_eq!(
        result.value.as_deref(),
        Some(r#"content(response(ok(),"text/html",(),"loop"))"#)
    );
    success(&mut session, "int iterations = 0;");
    let code = "while (true) { html(\"temporary\"); iterations += 1; }";
    let parse_checks = std::cell::Cell::new(0);
    let missing =
        Session::new().evaluate_with_interrupt("test:///content/interrupt", code, &|| {
            parse_checks.set(parse_checks.get() + 1);
            false
        });
    assert_eq!(missing.diagnostic.unwrap().kind, "UndeclaredVariable");
    let count = std::cell::Cell::new(0);
    let result = session.evaluate_with_interrupt("test:///content/interrupt", code, &|| {
        count.set(count.get() + 1);
        count.get() > parse_checks.get() + 500
    });
    assert_eq!(result.diagnostic.unwrap().kind, "Interrupted");
    assert!(result.display.is_none());
    assert_eq!(
        success(&mut session, "iterations > 0").value.as_deref(),
        Some("true")
    );
    assert_eq!(
        success(&mut session, "c.response.content").value.as_deref(),
        Some("\"saved\"")
    );
    assert_eq!(
        success(&mut session, "c").display.is_some(),
        cfg!(feature = "browser-content")
    );
    session.reset();
    assert_eq!(
        evaluate(&mut session, "c").diagnostic.unwrap().kind,
        "UndeclaredVariable"
    );
    assert_eq!(
        evaluate(&mut session, "Content::html(\"x\")")
            .diagnostic
            .unwrap()
            .kind,
        "UndeclaredModule"
    );
    success(&mut session, "data Content = mine();");
}

#[test]
fn imports_preserve_user_declarations_and_are_atomic() {
    for declaration in [
        "data Content = mine();",
        "data Response = mine();",
        "data Status = mine();",
        "alias Status = int;",
    ] {
        let mut session = Session::new();
        success(&mut session, declaration);
        let result = evaluate(&mut session, "import Content;");
        assert_eq!(
            result.diagnostic.unwrap().kind,
            "RedeclaredType",
            "{declaration}"
        );
        assert!(result.display.is_none());
        assert_eq!(
            evaluate(&mut session, "Content::html(\"x\")")
                .diagnostic
                .unwrap()
                .kind,
            if declaration == "data Content = mine();" {
                "UndeclaredVariable"
            } else {
                "UndeclaredModule"
            }
        );
    }
    let mut session = Session::new();
    success(&mut session, "data User = html(int n);");
    assert_eq!(
        evaluate(&mut session, "import Content;")
            .diagnostic
            .unwrap()
            .kind,
        "UnsupportedOverloading"
    );
    assert_eq!(
        success(&mut session, "html(7)").value.as_deref(),
        Some("html(7)")
    );
    success(&mut session, "data Status = mine();");
}

#[test]
fn errors_have_locations_and_no_display() {
    let mut session = imported();
    for (code, kind) in [
        ("html(1)", "CallFailed"),
        ("plainText()", "CallFailed"),
        ("Content::file(1)", "CallFailed"),
        ("Content::fileResponse(1)", "UndeclaredVariable"),
        ("content(\"id\", int (int n) { return n; })", "CallFailed"),
        ("value x = html(\"x\");", ""),
        ("x.response", "UnsupportedOperation"),
    ] {
        let result = evaluate(&mut session, code);
        if kind.is_empty() {
            assert!(result.diagnostic.is_none());
            continue;
        }
        let diagnostic = result.diagnostic.expect(code);
        assert_eq!(diagnostic.kind, kind, "{code}");
        assert_eq!(diagnostic.location.source, "test:///content");
        assert!(diagnostic.location.length > 0, "{code}: {diagnostic:?}");
        assert!(diagnostic.location.offset + diagnostic.location.length <= code.chars().count());
        assert!(result.display.is_none());
    }
}

#[test]
fn content_does_not_replace_collection_calls_or_user_functions() {
    let mut session = imported();
    for module in ["List", "Map", "Set"] {
        success(&mut session, &format!("import {module};"));
    }
    assert_eq!(
        success(&mut session, "head([7,8])").value.as_deref(),
        Some("7")
    );
    assert_eq!(
        success(&mut session, "delete((1:2),1)").value.as_deref(),
        Some("()")
    );
    success(&mut session, "str html(int n) = \"user\";");
    assert_eq!(
        success(&mut session, "html(1)").value.as_deref(),
        Some("\"user\"")
    );
    assert!(success(&mut session, "Content::html(\"native\")")
        .value
        .unwrap()
        .starts_with("content("));
}
