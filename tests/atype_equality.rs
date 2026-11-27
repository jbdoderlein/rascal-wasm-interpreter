use rascal_wasm_interpreter::{ModuleSource, Session};
use serde_json::Value;

#[test]
fn checker_equality_matches_the_pinned_jvm() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../experiments/atype-equality/cases.json")).unwrap();
    let reference: Vec<Value> = serde_json::from_str(include_str!(
        "../experiments/atype-equality/reference-results.json"
    ))
    .unwrap();
    let main = "test:///Main.rsc";
    let modules = [
        ModuleSource {
            source: main.into(),
            code: "module Main".into(),
        },
        ModuleSource {
            source: "test:///lang/rascalcore/check/AType.rsc".into(),
            code: r#"module lang::rascalcore::check::AType
data AType(str alabel = "") = aint() | astr();
@javaClass{org.rascalmpl.library.Type}
public java bool eq(value x, value y);
"#
            .into(),
        },
    ];
    let mut session = Session::new();
    assert_eq!(cases.len(), reference.len());
    for (case, observation) in cases.iter().zip(reference) {
        let name = case["name"].as_str().unwrap();
        let command = case["command"].as_str().unwrap();
        assert_eq!(observation["command"], command);
        assert_eq!(observation["passed"], true, "{name}: {observation}");
        let outcome = session.evaluate_workspace_with_interrupt(
            &format!("test:///repl/{name}"),
            command,
            main,
            &modules,
            &|| false,
        );
        let result = outcome.result;
        assert!(result.diagnostic.is_none(), "{name}: {result:?}");
        assert_eq!(
            result.value.as_deref().unwrap_or("void"),
            observation["actual"].as_str().unwrap(),
            "{name}"
        );
    }
}
