use super::*;
use std::cell::Cell;

#[test]
fn interrupt_during_assertion_search_does_not_consume_a_match() {
    let span = Span { start: 5, end: 22 };
    let program =
        Arc::new(Program::compile(r"/^(?=a)<x:a+>b$/", &|_| None, &|| false, span).unwrap());
    let subject = format!("{}b", "a".repeat(4096));
    let mut cursor = program.cursor(subject.clone(), span).unwrap();
    let polls = Cell::new(0);
    let interruption = cursor
        .next_with_range(
            &|| {
                polls.set(polls.get() + 1);
                polls.get() == 2
            },
            span,
        )
        .unwrap_err();
    assert_eq!(interruption.kind, "Interrupted");
    assert_eq!(interruption.span, span);
    let (bindings, range) = cursor.next_with_range(&|| false, span).unwrap().unwrap();
    assert_eq!(range, 0..subject.len());
    assert!(
        matches!(&bindings["x"].value, Value::String(value) if value == &subject[..subject.len() - 1])
    );
    assert!(cursor.next_with_range(&|| false, span).unwrap().is_none());
}

#[test]
fn assertion_subsearches_share_the_transition_budget() {
    let span = Span { start: 2, end: 15 };
    let program = Arc::new(Program::compile(r"/(?=[a]+b)a/", &|_| None, &|| false, span).unwrap());
    let mut cursor = program.cursor("a".repeat(4096), span).unwrap();
    let error = cursor.next_with_range(&|| false, span).unwrap_err();
    assert_eq!(error.kind, "ResourceLimit");
    assert_eq!(error.span, span);
}
