use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

fn check_extension(fixture: &str, names: &[&str]) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("experiments")
        .join(fixture);
    let read = |name: &str| std::fs::read_to_string(path.join(name)).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&read("cases.json")).unwrap();
    let reference: Vec<Value> = serde_json::from_str(&read("reference-results.json")).unwrap();
    let active = "workspace:///Shell.rsc";
    let mut modules = vec![ModuleSource {
        source: active.into(),
        code: "module Shell".into(),
    }];
    for name in names {
        let file = format!("{name}.rsc");
        modules.push(ModuleSource {
            source: format!("workspace:///{file}"),
            code: read(&file),
        });
    }
    assert_eq!(cases.len(), reference.len());
    let mut session = Session::new();
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        let command = case["command"].as_str().unwrap();
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        assert_eq!(observation["command"], command);
        if case["freshSession"] == true {
            session.reset();
        }
        let source = format!("test:///repl/{name}");
        let result = session
            .evaluate_workspace_with_interrupt(&source, command, active, &modules, &|| false)
            .result;
        if let Some(kind) = observation["error"].as_str() {
            let diagnostic = result.diagnostic.expect(name);
            assert_eq!(diagnostic.kind, kind, "{name}: {diagnostic:?}");
            let location = observation["errorLocation"].as_str().unwrap();
            let (uri, range) = location.split_once("|(").unwrap();
            let mut coordinates = range.split(',');
            assert_eq!(
                diagnostic.location.source,
                uri.trim_start_matches('|'),
                "{name}"
            );
            assert_eq!(
                diagnostic.location.offset,
                coordinates.next().unwrap().parse::<usize>().unwrap(),
                "{name}"
            );
            assert_eq!(
                diagnostic.location.length,
                coordinates.next().unwrap().parse::<usize>().unwrap(),
                "{name}"
            );
        } else {
            assert!(result.diagnostic.is_none(), "{name}: {result:?}");
            assert_eq!(
                result.value.as_deref().unwrap_or("void"),
                observation["actual"],
                "{name}"
            );
        }
    }
}

#[test]
fn content_extension_matches_the_pinned_jvm() {
    check_extension(
        "content-extension",
        &["ContentFacade", "ContentChain", "ContentImportOnly"],
    );
}

#[test]
fn parse_tree_extension_matches_the_pinned_jvm() {
    check_extension("parsetree-extension", &["TreeFacade", "TreeChain"]);
}
