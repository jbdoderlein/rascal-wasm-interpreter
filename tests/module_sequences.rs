use rascal_wasm_interpreter::{ModuleSource, Session};
use std::cell::Cell;

#[test]
fn long_sources_reach_results_or_explicit_language_limits_with_bounded_work() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../experiments/module-sequences/checks.json")).unwrap();
    for case in cases {
        let mut session = Session::new();
        let modules: Vec<ModuleSource> = serde_json::from_value(case["modules"].clone()).unwrap();
        let source = case["source"].as_str().unwrap();
        let polls = Cell::new(0u64);
        let result = session.evaluate_workspace_with_interrupt(
            "test:///long",
            case["code"].as_str().unwrap(),
            source,
            &modules,
            &|| {
                polls.set(polls.get() + 1);
                polls.get() > case["budget"].as_u64().unwrap()
            },
        );
        if let Some(error) = case["error"].as_str() {
            let d = result
                .result
                .diagnostic
                .expect("The unsupported type must have a diagnostic.");
            assert_eq!(d.kind, error, "{}: {d:?}", case["name"]);
            assert_eq!(d.location.source, source);
            assert_eq!(d.location.offset, case["offset"].as_u64().unwrap() as usize);
            assert_eq!(d.location.length, case["length"].as_u64().unwrap() as usize);
        } else {
            assert!(result.result.diagnostic.is_none(), "{result:?}");
            assert_eq!(result.result.value.as_deref(), case["expected"].as_str());
            assert_eq!(
                result.module.unwrap().name,
                case["module"].as_str().unwrap()
            );
        }
    }
}
