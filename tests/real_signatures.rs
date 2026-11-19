use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;
#[test]
fn real_type_metadata_preserves_the_numeric_distinction() {
    let mut session = Session::new();
    for (code, expected) in [
        ("import Type;", "void"),
        ("#real!=#int && #real!=#num;", "true"),
        ("real passthrough(real x)=x;", "real passthrough(real);"),
        ("typeOf(passthrough)==(#real(real)).symbol;", "true"),
        (r#"(#real:"real")[#real];"#, r#""real""#),
    ] {
        let result = session.evaluate("test:///real-type", code);
        assert!(result.diagnostic.is_none(), "{code}: {result:?}");
        assert_eq!(result.value.as_deref().unwrap_or("void"), expected);
    }
    assert_eq!(
        session
            .evaluate("test:///real-type", "real bad=1;")
            .diagnostic
            .unwrap()
            .kind,
        "UnexpectedType"
    );
}
#[test]
fn unchanged_salix_sources_execute_the_integer_counter_cycle() {
    let suite: serde_json::Value = serde_json::from_str(include_str!(
        "../experiments/real-numbers/source-checks.json"
    ))
    .unwrap();
    let modules: Vec<ModuleSource> = serde_json::from_value(suite["modules"].clone()).unwrap();
    let mut session = Session::new();
    for case in suite["cases"].as_array().unwrap() {
        let polls = Cell::new(0usize);
        let result = session.evaluate_workspace_with_interrupt(
            "test:///counter",
            case["code"].as_str().unwrap(),
            suite["active"].as_str().unwrap(),
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > 15_000_000
            },
        );
        assert!(result.result.diagnostic.is_none(), "{result:?}");
        assert_eq!(result.result.value.as_deref(), case["expected"].as_str());
    }
}
