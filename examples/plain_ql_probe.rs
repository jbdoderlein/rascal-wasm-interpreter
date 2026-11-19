//! Execute the plain QL Content callback with the public browser host interface.
use rascal_wasm_interpreter::{ModuleSource, Session};
use serde::Deserialize;
use std::{collections::BTreeMap, fs};
#[derive(Deserialize)]
struct Workspace {
    active: String,
    modules: Vec<ModuleSource>,
}
fn main() {
    let workspace: Workspace = serde_json::from_str(
        &fs::read_to_string("examples/plain-ql/generated/modules.json").unwrap(),
    )
    .unwrap();
    let mut session = Session::new();
    let result = session.evaluate_content_with_interrupt(
        "test:///plain-ql",
        "main();",
        Some((&workspace.active, &workspace.modules)),
        &|| false,
    );
    println!("factory: {}", serde_json::to_string(&result).unwrap());
    let Some(preview) = result.result.preview else {
        return;
    };
    for (name, path, payload) in [
        ("boot", "/", None),
        ("init", "/QL/init", None),
        (
            "show",
            "/QL/msg",
            Some(r#"{"id":6,"type":"nothing","maps":""}"#),
        ),
        (
            "price",
            "/QL/msg",
            Some(r#"{"id":11,"type":"string","value":"120","maps":""}"#),
        ),
        (
            "debt",
            "/QL/msg",
            Some(r#"{"id":9,"type":"string","value":"20","maps":""}"#),
        ),
    ] {
        let parameters = payload
            .into_iter()
            .map(|p| ("payload".into(), p.into()))
            .collect::<BTreeMap<String, String>>();
        let result =
            session.content_request_with_interrupt(&preview.handle, path, parameters, &|| false);
        println!("{name}: {}", serde_json::to_string(&result).unwrap());
        if let Some(response) = &result.response {
            fs::write(
                format!(
                    "experiments/plain-ql/native-{name}.{}",
                    if name == "boot" { "html" } else { "json" }
                ),
                &response.body,
            )
            .unwrap();
        }
        if result.diagnostic.is_some() {
            break;
        }
    }
}
