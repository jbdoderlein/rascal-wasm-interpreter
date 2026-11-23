use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};

fn modules() -> Vec<ModuleSource> {
    vec![
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///util/Reflective.rsc".into(),
            code: include_str!("../experiments/reflective-library/ReflectiveApi.rsc").into(),
        },
        ModuleSource {
            source: "workspace:///ReflectiveChecks.rsc".into(),
            code: include_str!("../experiments/reflective-library/ReflectiveChecks.rsc").into(),
        },
    ]
}
fn session() -> Session {
    let mut session = Session::new();
    session.set_resource_reader(
        ProjectFileReader::new(
            [(
                "reflective".into(),
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("experiments/reflective-library/fixtures"),
            )]
            .into(),
        )
        .unwrap(),
    );
    session
}
#[test]
fn reflective_parsing_matches_the_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/reflective-library/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/reflective-library/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), reference.len());
    let mut session = session();
    let modules = modules();
    for (case, observed) in cases.iter().zip(reference) {
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true, "{observed}");
        let actual = session
            .evaluate_workspace_with_interrupt(
                "test:///reflective",
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(actual.diagnostic.is_none(), "{}: {actual:?}", case["name"]);
        assert_eq!(
            actual.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn unsupported_reflection_is_explicit_and_the_session_recovers() {
    let mut session = session();
    let modules = modules();
    let result = session
        .evaluate_workspace_with_interrupt(
            "test:///reflective-setup",
            "import util::Reflective;",
            &modules[0].source,
            &modules,
            &|| false,
        )
        .result;
    assert!(result.diagnostic.is_none(), "{result:?}");
    let result = session.evaluate(
        "test:///reflective-unsupported",
        "evalCommands([\"1+1;\"],|test:///nested|);",
    );
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "UnsupportedOperation");
    assert!(error.message.contains("util::Reflective::evalCommands"));
    assert_eq!(
        session
            .evaluate("test:///reflective-recovery", "inCompiledMode();")
            .value
            .as_deref(),
        Some("false")
    );
}

#[test]
fn unknown_qualified_syntax_type_is_rejected() {
    let mut session = session();
    let modules = modules();
    let setup = session
        .evaluate_workspace_with_interrupt(
            "test:///qualified-setup",
            "import util::Reflective;",
            &modules[0].source,
            &modules,
            &|| false,
        )
        .result;
    assert!(setup.diagnostic.is_none(), "{setup:?}");
    let result = session.evaluate("test:///qualified-error", "Bogus::Module tree;");
    assert_eq!(result.diagnostic.unwrap().kind, "UndeclaredType");
}

#[test]
fn original_reflective_import_reports_the_missing_manifest_binding() {
    let mut session = Session::new();
    let result = session.evaluate("test:///original-reflective", "import util::Reflective;");
    let error = result.diagnostic.unwrap();
    assert_eq!(error.kind, "UnsupportedOperation");
    assert!(
        error.message.contains("lang::manifest::IO::readManifest"),
        "{error:?}"
    );
    assert_eq!(error.location.source, "stdlib:///lang/manifest/IO.rsc");
    assert_eq!(
        session
            .evaluate("test:///recovery", "1+1;")
            .value
            .as_deref(),
        Some("2")
    );
}
