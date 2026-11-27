use rascal_wasm_interpreter::{ModuleSource, ProjectFileReader, Session};

#[test]
fn manifest_reader_matches_pinned_jvm() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/manifest-io/cases.json")).unwrap();
    let reference: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/manifest-io/reference-results.json"
    ))
    .unwrap();
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///ManifestCases.rsc".into(),
            code: include_str!("../experiments/manifest-io/ManifestCases.rsc").into(),
        },
    ];
    let mut session = Session::new();
    session.set_resource_reader(
        ProjectFileReader::new(
            [(
                "manifest".into(),
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("experiments/manifest-io/fixtures"),
            )]
            .into(),
        )
        .unwrap(),
    );
    assert_eq!(cases.len(), reference.len());
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observation["command"]);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &format!("test:///repl/{name}"),
                case["command"].as_str().unwrap(),
                &modules[0].source,
                &modules,
                &|| false,
            )
            .result;
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            case["expected"].as_str().unwrap(),
            "{name}"
        );
    }
    let result = session.evaluate(
        "test:///repl/malformed-manifest",
        "import lang::manifest::IO;",
    );
    assert!(result.diagnostic.is_none(), "{result:?}");
    let result = session.evaluate(
        "test:///repl/malformed-manifest",
        "readManifest(|project://manifest/bad-key.txt|);",
    );
    let diagnostic = result.diagnostic.expect("Malformed manifest is rejected");
    assert_eq!(diagnostic.kind, "IO");
    assert_eq!(diagnostic.location.source, "stdlib:///lang/manifest/IO.rsc");
}
