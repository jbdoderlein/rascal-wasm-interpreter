use super::*;
use std::cell::Cell;

fn program(raw: &str, span: Span) -> Arc<Program> {
    Program::compile(raw, &|_| None, &|| false, span, &RefCell::default()).unwrap()
}
#[test]
fn equal_expansions_share_a_program_and_the_cache_has_a_limit() {
    let span = Span { start: 0, end: 1 };
    let cache = RefCell::default();
    let compile = |raw: &str, x: &str| {
        let value = |_: &str| Some(TypedValue::plain(Value::String(x.into())));
        Program::compile(raw, &value, &|| false, span, &cache).unwrap()
    };
    let first = compile("/<x><y:.*>/", "a");
    assert!(Arc::ptr_eq(&first, &compile("/<x><y:.*>/", "a")));
    assert!(!Arc::ptr_eq(&first, &compile("/<x><y:.*>/", "b")));
    // The text is equal, but the names or the flags are different.
    assert!(!Arc::ptr_eq(&first, &compile("/<x><z:.*>/", "a")));
    assert!(!Arc::ptr_eq(&first, &compile("/<x><y:.*>/i", "a")));
    for i in 0..1000 {
        compile("/<x>.*/", &format!("{i} {}", "a".repeat(1000)));
        assert!(cache.borrow().memory <= CACHE_LIMIT);
    }
    let kept = cache.borrow().programs.len();
    assert!((10..1000).contains(&kept), "{kept}");
}

#[test]
fn interrupt_during_assertion_search_does_not_consume_a_match() {
    let span = Span { start: 5, end: 22 };
    let program = program(r"/^(?=a)<x:a+>b$/", span);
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
    let program = program(r"/(?=[a]+b)a/", span);
    let mut cursor = program.cursor("a".repeat(4096), span).unwrap();
    let error = cursor.next_with_range(&|| false, span).unwrap_err();
    assert_eq!(error.kind, "ResourceLimit");
    assert_eq!(error.span, span);
}
