use rascal_wasm_interpreter::Session;
use serde_json::Value;

#[test]
fn text_libraries_match_the_pinned_jvm() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/text-library-cases.json"
    ))
    .unwrap();
    let observations: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/reference/text-library-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    let mut failures = Vec::new();
    for (case, expected) in cases.iter().zip(&observations) {
        assert_eq!(case["name"], expected["name"]);
        assert_eq!(case["command"], expected["command"]);
        assert_eq!(case["referenceRevision"], expected["referenceRevision"]);
        assert_eq!(expected["passed"], true, "{}", case["name"]);
        if case["freshSession"] == true {
            session.reset();
        }
        let name = case["name"].as_str().unwrap();
        let code = case["command"].as_str().unwrap();
        let source = format!("test:///repl/{name}");
        let actual = session.evaluate(&source, code);
        let kind = if case["implementationStatus"] == "unsupported" {
            assert_eq!(case["category"], "reference-observation");
            assert!(case["runtimeUnsupportedReason"].is_string());
            Some(case["expectedNativeError"].as_str().unwrap())
        } else if expected["error"] == "Throw" {
            Some(
                case["expectedKind"]
                    .as_str()
                    .expect("Throw requires expectedKind"),
            )
        } else {
            expected["error"].as_str()
        };
        if let Some(kind) = kind {
            if actual.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(kind) {
                failures.push(format!("{name}: expected {kind}, got {actual:?}"));
            }
        } else if actual.diagnostic.is_some()
            || actual.value.as_deref().unwrap_or("void") != expected["actual"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {actual:?}",
                expected["actual"]
            ));
        }
        if let Some(diagnostic) = actual.diagnostic {
            assert_eq!(diagnostic.location.source, source, "{name}");
            assert!(
                diagnostic.location.offset + diagnostic.location.length <= code.chars().count(),
                "{name}: {diagnostic:?}"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn text_library_imports_and_reset_control_visibility() {
    let mut session = Session::new();
    for module in ["String", "Boolean", "Node"] {
        let code = match module {
            "String" => "String::size(\"a\");",
            "Boolean" => "Boolean::toInt(true);",
            _ => "Node::arity(1);",
        };
        let before = session.evaluate("test:///text-visibility", code);
        assert_eq!(before.diagnostic.unwrap().kind, "UndeclaredModule");
        let imported = session.evaluate("test:///text-visibility", &format!("import {module};"));
        assert!(imported.diagnostic.is_none(), "{module}: {imported:?}");
        session.reset();
        let after = session.evaluate("test:///text-visibility", code);
        assert_eq!(after.diagnostic.unwrap().kind, "UndeclaredModule");
    }
}

#[test]
fn lower_case_is_available_through_string_imports() {
    let mut session = Session::new();
    let source = "test:///text-lower-case";
    let imported = session.evaluate(source, "import String;");
    assert!(imported.diagnostic.is_none(), "{imported:?}");
    for code in [
        r#"toLowerCase("Function ID") == "function id";"#,
        r#"String::toLowerCase("Éİ𐐀") == "éi̇𐐨";"#,
        r#"toLowerCase("") == "";"#,
    ] {
        let result = session.evaluate(source, code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref(), Some("true"), "{code}");
    }

    let result = session.evaluate(source, r#"toLowerCase("ΟΣ");"#);
    assert_eq!(result.diagnostic.unwrap().kind, "UnsupportedOperation");
}

#[test]
fn empty_padding_reports_an_explicit_runtime_limit() {
    // The reference loop does not advance. Do not execute these cases on the JVM.
    let mut session = Session::new();
    let imported = session.evaluate("test:///text-padding", "import String;");
    assert!(imported.diagnostic.is_none(), "{imported:?}");
    for code in [
        "left(\"a\",2,\"\");",
        "right(\"a\",2,\"\");",
        "center(\"a\",2,\"\");",
    ] {
        let actual = session.evaluate("test:///text-padding", code);
        let diagnostic = actual
            .diagnostic
            .expect("Empty padding must report a limit");
        assert_eq!(diagnostic.kind, "UnsupportedOperation", "{code}");
        assert_eq!(diagnostic.location.source, "test:///text-padding");
        assert!(diagnostic.location.offset + diagnostic.location.length <= code.chars().count());
    }
}
