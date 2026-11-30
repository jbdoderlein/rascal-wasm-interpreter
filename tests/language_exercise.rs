#[path = "../experiments/language-exercise/support.rs"]
mod support;

use std::collections::BTreeMap;

#[test]
fn user_exercise_passes_in_isolation_and_as_a_module() {
    let inventory: support::Inventory = serde_json::from_str(include_str!(
        "../experiments/language-exercise/inventory.json"
    ))
    .unwrap();
    let cases: Vec<support::Case> =
        serde_json::from_str(include_str!("../experiments/language-exercise/cases.json")).unwrap();
    let expected: BTreeMap<String, String> = serde_json::from_str(include_str!(
        "../experiments/language-exercise/expected.json"
    ))
    .unwrap();
    let source=include_str!("../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc");
    assert_eq!(inventory.sha256.len(), 64);
    let actual = support::run(&inventory, &cases, source);
    assert_eq!(actual.len(), expected.len());
    for observation in actual {
        let expected = &expected[&observation.name];
        assert!(
            observation.status == *expected
                || (expected == "unsupported" && observation.status == "passed"),
            "{}: expected {expected}; observed {observation:?}",
            observation.name
        );
    }
    let module = support::run_module(&inventory, source);
    assert!(module.result.diagnostic.is_none(), "{module:?}");
    assert_eq!(module.result.value.as_deref(), Some("0"));
    assert!(module.module.is_some(), "{module:?}");
}
