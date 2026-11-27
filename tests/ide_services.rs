use rascal_wasm_interpreter::{ModuleSource, Session};

#[test]
fn ide_services_report_headless_results() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/ide-services/cases.json")).unwrap();
    let observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../experiments/ide-services/reference-results.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), observations.len());
    let mut session = Session::new();
    // The fixture isolates native service calls from the editor dependencies.
    let modules = [
        ModuleSource {
            source: "workspace:///Shell.rsc".into(),
            code: "module Shell".into(),
        },
        ModuleSource {
            source: "workspace:///util/IDEServices.rsc".into(),
            code: include_str!("../stdlib/util/IDEServices.rsc")
                .replace("import analysis::diff::edits::ExecuteTextEdits;", "")
                .replace("extend Content;", "import Content;"),
        },
        ModuleSource {
            source: "workspace:///analysis/diff/edits/TextEdits.rsc".into(),
            code:
                "module analysis::diff::edits::TextEdits data FileSystemChange = removed(loc file);"
                    .into(),
        },
    ];
    let mut evaluate = |source: &str, code: &str| {
        session
            .evaluate_workspace_with_interrupt(source, code, &modules[0].source, &modules, &|| {
                false
            })
            .result
    };
    for (case, observed) in cases.iter().zip(observations) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(case["command"], observed["command"]);
        assert_eq!(observed["passed"], true, "{observed}");
        let expected_output = match name {
            "browse" => "Desktop not supported, cannot open browser\n",
            "edit" => "Desktop not supported, cannot open editor\n",
            "log" => "[INFO] |file:///file.rsc|: Log marker\n",
            "show" => "[WARNING] |file:///file.rsc|: Show marker\n",
            "register" => "[ERROR] |file:///file.rsc|: Register marker\n",
            _ => "",
        };
        let result = evaluate(
            &format!("test:///repl/{name}"),
            case["command"].as_str().unwrap(),
        );
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(result.value.as_deref().unwrap_or("void"), "void");
        assert_eq!(result.output, expected_output, "{name}");
    }

    let result = evaluate("test:///import-content", "import Content;");
    assert!(result.diagnostic.is_none(), "{result:?}");

    for command in [
        "showInteractiveContent(html(\"example\"));",
        "applyDocumentsEdits([removed(|project://test/example|)]);",
    ] {
        let result = evaluate("test:///unavailable-ide-host", command);
        let error = result.diagnostic.expect(command);
        assert_eq!(error.kind, "UnsupportedOperation", "{command}: {error:?}");
        assert_eq!(error.location.source, modules[1].source);
        assert!(result.output.is_empty());
    }
}
