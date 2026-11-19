use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn private_types_match_the_pinned_import_and_extension_cases() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("experiments/spacetime-ql/private-types");
    let cases: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(directory.join("cases.json")).unwrap())
            .unwrap();
    let observations: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(directory.join("results.json")).unwrap())
            .unwrap();
    let mut modules = vec![ModuleSource {
        source: "test:///Main.rsc".into(),
        code: "module Main".into(),
    }];
    for entry in std::fs::read_dir(directory.join("modules")).unwrap() {
        let path = entry.unwrap().path();
        modules.push(ModuleSource {
            source: format!("test:///{}", path.file_name().unwrap().to_str().unwrap()),
            code: std::fs::read_to_string(path).unwrap(),
        });
    }
    let mut session = Session::new();
    let mut failures = vec![];
    for (case, observed) in cases.iter().zip(&observations) {
        assert_eq!(case["name"], observed["name"]);
        assert_eq!(observed["passed"], true);
        let name = case["name"].as_str().unwrap();
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let result = session
            .evaluate_workspace_with_interrupt(
                &source,
                case["command"].as_str().unwrap(),
                "test:///Main.rsc",
                &modules,
                &|| false,
            )
            .result;
        if let Some(error) = case["expectedError"].as_str() {
            if result.diagnostic.as_ref().map(|d| d.kind.as_str()) != Some(error) {
                failures.push(format!("{name}: expected {error}, got {result:?}"));
            }
            if let Some(diagnostic) = &result.diagnostic {
                let location = observed["errorLocation"].as_str().unwrap();
                let (uri, region) = location.rsplit_once("|(").unwrap();
                let mut numbers = region.split(',');
                let offset: usize = numbers.next().unwrap().parse().unwrap();
                let length: usize = numbers.next().unwrap().parse().unwrap();
                let expected_source = if uri.starts_with("|file://") {
                    format!("test:///{}", uri.rsplit('/').next().unwrap())
                } else {
                    source.clone()
                };
                assert_eq!(diagnostic.location.source, expected_source, "{name}");
                if error == "UndeclaredVariable" {
                    assert_eq!(diagnostic.location.offset, offset, "{name}");
                    assert_eq!(diagnostic.location.length, length, "{name}");
                }
            }
        } else if result.diagnostic.is_some()
            || result.value.as_deref().unwrap_or("void") != case["expected"].as_str().unwrap()
        {
            failures.push(format!(
                "{name}: expected {}, got {result:?}",
                case["expected"]
            ));
        }
    }
    assert_eq!(cases.len(), observations.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
