use rascal_wasm_interpreter::{Position, Source, Span};

#[test]
fn unicode_positions_do_not_use_utf8_or_utf16_lengths() {
    let source = Source::new("test:///unicode", "a🦀e\u{301}");
    assert_eq!(source.len(), 4);
    assert_eq!(source.byte_offset(2), Some(5));
    assert_eq!(source.byte_offset(4), Some(8));
    assert_eq!(source.slice(Span { start: 1, end: 2 }), Some("🦀"));
    assert_eq!(source.slice(Span { start: 2, end: 4 }), Some("e\u{301}"));
    let location = source.location(Span { start: 1, end: 4 }).unwrap();
    assert_eq!(location.source, "test:///unicode");
    assert_eq!((location.offset, location.length), (1, 3));
    assert_eq!(location.begin, Position { line: 1, column: 1 });
    assert_eq!(location.end, Position { line: 1, column: 4 });
}

#[test]
fn line_starts_follow_lf_crlf_and_internal_cr() {
    // These positions follow PositionStore.index in the pinned reference.
    let source = Source::new("test:///lines", "a\r\nβ\rc\nd");
    for (offset, line, column) in [(0, 1, 0), (3, 2, 0), (5, 3, 0), (7, 4, 0), (8, 4, 1)] {
        assert_eq!(source.position(offset), Some(Position { line, column }));
    }
}

#[test]
fn empty_input_and_invalid_spans_are_distinct() {
    let source = Source::new("test:///empty", "");
    assert!(source.is_empty());
    assert_eq!(source.position(0), Some(Position { line: 1, column: 0 }));
    assert_eq!(source.slice(Span { start: 0, end: 0 }), Some(""));
    assert_eq!(
        source.location(Span { start: 0, end: 0 }).unwrap().length,
        0
    );
    assert!(source.position(1).is_none());
    assert!(source.byte_offset(1).is_none());
    assert!(source.slice(Span { start: 1, end: 0 }).is_none());
    assert!(source.location(Span { start: 1, end: 0 }).is_none());
    assert!(source.slice(Span { start: 0, end: 1 }).is_none());
    assert!(source.location(Span { start: 0, end: 1 }).is_none());
}
