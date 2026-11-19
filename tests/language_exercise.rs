#[path = "../experiments/language-exercise/support.rs"]
mod support;

use std::collections::BTreeMap;

#[test]
fn user_exercise_keeps_supported_cases_and_records_unsupported_cases() {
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
}
