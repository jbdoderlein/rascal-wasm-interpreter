use std::collections::BTreeSet;

use rascal_wasm_interpreter::{
    Expected, Grammar, GrammarBuilder, GrammarError, NodeId, NodeKind, ParseForest, Span, Symbol,
};

fn grammar(start: &str, rules: &[(&str, &str, &[&str])]) -> Grammar {
    let mut builder = GrammarBuilder::new();
    let names: BTreeSet<_> = rules.iter().map(|(head, _, _)| *head).collect();
    let ids: std::collections::BTreeMap<_, _> = names
        .iter()
        .map(|name| (*name, builder.nonterminal(*name)))
        .collect();
    for (head, label, body) in rules {
        let symbols = body
            .iter()
            .map(|name| match ids.get(name) {
                Some(id) => Symbol::from(*id),
                None => Symbol::literal(*name),
            })
            .collect();
        builder.production(ids[head], *label, symbols);
    }
    builder.build(ids[start]).unwrap()
}

// Use this helper only for the small acyclic fixtures.
fn shape(grammar: &Grammar, forest: &ParseForest, id: NodeId) -> String {
    let node = forest.node(id);
    match &node.kind {
        NodeKind::Literal(text) => format!("{text:?}"),
        NodeKind::Character(character) => format!("{character:?}"),
        NodeKind::Skipped { .. } => unreachable!("This parser does not recover."),
        NodeKind::Nonterminal { alternatives, .. } => {
            let alternatives: BTreeSet<_> = alternatives
                .iter()
                .map(|alternative| {
                    let children: Vec<_> = alternative
                        .children
                        .iter()
                        .map(|child| shape(grammar, forest, *child))
                        .collect();
                    format!(
                        "{}({})",
                        grammar.production(alternative.production).label,
                        children.join(",")
                    )
                })
                .collect();
            alternatives.into_iter().collect::<Vec<_>>().join("|")
        }
    }
}

#[test]
fn direct_left_recursion_preserves_ordered_children() {
    // Reference: rascal/test/org/rascalmpl/test/parser/LeftRecursion.java.
    let grammar = grammar(
        "S",
        &[
            ("S", "start", &["A"]),
            ("A", "append", &["A", "a"]),
            ("A", "atom", &["a"]),
        ],
    );
    let forest = grammar.parse("test:///left", "aaa").unwrap();
    assert_eq!(
        shape(&grammar, &forest, forest.root()),
        "start(append(append(atom(\"a\"),\"a\"),\"a\"))"
    );
    assert!(!forest.has_ambiguity());
    assert!(!forest.has_cycles());
}

#[test]
fn indirect_left_recursion_consumes_input() {
    let grammar = grammar(
        "S",
        &[
            ("S", "start", &["A"]),
            ("A", "append", &["S", "a"]),
            ("A", "atom", &["a"]),
        ],
    );
    let forest = grammar.parse("test:///indirect", "aaa").unwrap();
    assert_eq!(
        shape(&grammar, &forest, forest.root()),
        "start(append(start(append(start(atom(\"a\")),\"a\")),\"a\"))"
    );
    assert!(!forest.has_cycles());
}

#[test]
fn finite_ambiguity_keeps_both_partitions() {
    let grammar = grammar(
        "E",
        &[("E", "add", &["E", "+", "E"]), ("E", "atom", &["n"])],
    );
    let forest = grammar.parse("test:///ambiguous", "n+n+n").unwrap();
    let alternatives = forest.node(forest.root()).alternatives();
    assert_eq!(alternatives.len(), 2);
    let partitions: BTreeSet<_> = alternatives
        .iter()
        .map(|alternative| {
            assert_eq!(grammar.production(alternative.production).label, "add");
            assert_eq!(alternative.children.len(), 3);
            let left = forest.node(alternative.children[0]);
            let right = forest.node(alternative.children[2]);
            (left.span.end, right.span.start)
        })
        .collect();
    assert_eq!(partitions, BTreeSet::from([(1, 2), (3, 4)]));
    assert!(forest.has_ambiguity());
    assert!(!forest.has_cycles());
}

#[test]
fn distinct_productions_survive_reference_ambiguity() {
    // Reference: rascal/test/org/rascalmpl/test/parser/Ambiguous1.java.
    let grammar = grammar(
        "S",
        &[
            ("S", "indirect", &["A"]),
            ("S", "direct", &["a"]),
            ("A", "atom", &["a"]),
        ],
    );
    let forest = grammar.parse("test:///alternatives", "a").unwrap();
    assert_eq!(
        shape(&grammar, &forest, forest.root()),
        "direct(\"a\")|indirect(atom(\"a\"))"
    );
    assert!(forest.has_ambiguity());
}

#[test]
fn nullable_symbol_before_a_terminal_keeps_both_languages() {
    let grammar = grammar(
        "S",
        &[
            ("S", "start", &["A", "b"]),
            ("A", "empty", &[]),
            ("A", "present", &["a"]),
        ],
    );
    for (input, expected) in [
        ("b", "start(empty(),\"b\")"),
        ("ab", "start(present(\"a\"),\"b\")"),
    ] {
        let forest = grammar.parse("test:///nullable", input).unwrap();
        assert_eq!(shape(&grammar, &forest, forest.root()), expected);
    }
}

#[test]
fn empty_alternatives_remain_distinct() {
    let grammar = grammar(
        "S",
        &[
            ("S", "first", &["A"]),
            ("S", "second", &["B"]),
            ("A", "emptyA", &[]),
            ("B", "emptyB", &[]),
        ],
    );
    let forest = grammar.parse("test:///empty", "").unwrap();
    assert_eq!(
        shape(&grammar, &forest, forest.root()),
        "first(emptyA())|second(emptyB())"
    );
    assert_eq!(forest.node(forest.root()).span, Span { start: 0, end: 0 });
    assert!(forest.has_ambiguity());
    assert!(!forest.has_cycles());
}

#[test]
fn binary_nullable_cycles_retain_a_finite_graph() {
    // Reference: rascal/test/org/rascalmpl/test/parser/CycleEpsilon.java.
    let grammar = grammar(
        "S",
        &[
            ("S", "start", &["A"]),
            ("A", "binary", &["A", "A"]),
            ("A", "empty", &[]),
            ("A", "atom", &["a"]),
        ],
    );
    for input in ["", "a"] {
        let forest = grammar.parse("test:///cycles", input).unwrap();
        assert!(forest.has_cycles());
        assert!(forest.has_ambiguity());
        assert!(forest.nodes().len() < 20);
        assert_eq!(
            forest.node(forest.root()).span,
            Span {
                start: 0,
                end: input.len()
            }
        );
    }
}

#[test]
fn unit_cycle_preserves_the_empty_derivation() {
    let grammar = grammar("A", &[("A", "cycle", &["A"]), ("A", "empty", &[])]);
    let forest = grammar.parse("test:///unit-cycle", "").unwrap();
    let alternatives = forest.node(forest.root()).alternatives();
    assert_eq!(alternatives.len(), 2);
    assert!(alternatives
        .iter()
        .any(|alternative| alternative.children.is_empty()));
    assert!(alternatives
        .iter()
        .any(|alternative| alternative.children == [forest.root()]));
    assert!(forest.has_cycles());
}

#[test]
fn nullable_prefixes_and_suffixes_do_not_hide_recursion() {
    for rules in [
        vec![
            ("A", "recursive", &["B", "A", "x"][..]),
            ("A", "atom", &["x"][..]),
            ("B", "empty", &[][..]),
        ],
        vec![
            ("A", "recursive", &["x", "A", "B"][..]),
            ("A", "atom", &["x"][..]),
            ("B", "empty", &[][..]),
        ],
    ] {
        let grammar = grammar("A", &rules);
        let forest = grammar.parse("test:///hidden", "xxx").unwrap();
        assert_eq!(forest.node(forest.root()).span, Span { start: 0, end: 3 });
        assert!(!forest.has_cycles());
        assert!(!forest.has_ambiguity());
    }
}

#[test]
fn late_continuations_and_rule_order_preserve_results() {
    let rules = [
        ("S", "direct", &["A", "X"][..]),
        ("S", "late", &["B", "A", "X"][..]),
        ("A", "emptyA", &[][..]),
        ("B", "emptyB", &[][..]),
        ("X", "x", &["x"][..]),
    ];
    for shift in 0..rules.len() {
        let mut reordered = rules.to_vec();
        reordered.rotate_left(shift);
        for reverse in [false, true] {
            if reverse {
                reordered.reverse();
            }
            let grammar = grammar("S", &reordered);
            let forest = grammar.parse("test:///late", "x").unwrap();
            assert_eq!(
                shape(&grammar, &forest, forest.root()),
                "direct(emptyA(),x(\"x\"))|late(emptyB(),emptyA(),x(\"x\"))"
            );
            let alternatives = forest.node(forest.root()).alternatives();
            assert_eq!(alternatives.len(), 2);
            let direct = alternatives
                .iter()
                .find(|alt| grammar.production(alt.production).label == "direct")
                .unwrap();
            let late = alternatives
                .iter()
                .find(|alt| grammar.production(alt.production).label == "late")
                .unwrap();
            assert_eq!(direct.children[0], late.children[1]);
        }
    }
}

#[test]
fn later_child_alternatives_are_visible_through_existing_parents() {
    let grammar = grammar(
        "S",
        &[
            ("S", "start", &["A"]),
            ("A", "short", &["B"]),
            ("A", "long", &["C"]),
            ("B", "b", &["a"]),
            ("C", "c", &["D"]),
            ("D", "d", &["a"]),
        ],
    );
    let forest = grammar.parse("test:///shared", "a").unwrap();
    assert_eq!(forest.node(forest.root()).alternatives().len(), 1);
    assert_eq!(
        shape(&grammar, &forest, forest.root()),
        "start(long(c(d(\"a\")))|short(b(\"a\")))"
    );
    assert!(forest.has_ambiguity());
}

#[test]
fn unproductive_recursion_rejects_without_looping() {
    let grammar = grammar("A", &[("A", "cycle", &["A"])]);
    let error = grammar.parse("test:///unproductive", "").unwrap_err();
    assert_eq!((error.location.offset, error.location.length), (0, 0));
}

#[test]
fn a_successful_prefix_does_not_accept_trailing_input() {
    let grammar = grammar("S", &[("S", "a", &["a"])]);
    let error = grammar.parse("test:///trailing", "ab").unwrap_err();
    assert_eq!(error.location.source, "test:///trailing");
    assert_eq!(error.location.offset, 1);
    assert_eq!(error.expected, [Expected::EndOfInput]);
}

#[test]
fn character_classes_and_partial_literals_report_codepoint_offsets() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    builder.production(
        s,
        "digit",
        vec![Symbol::literal("🦀"), Symbol::CharClass(vec![('0', '9')])],
    );
    let grammar = builder.build(s).unwrap();
    let forest = grammar.parse("test:///class", "🦀7").unwrap();
    let children = &forest.node(forest.root()).alternatives()[0].children;
    assert_eq!(forest.node(children[1]).kind, NodeKind::Character('7'));
    let error = grammar.parse("test:///class", "🦀?").unwrap_err();
    assert_eq!((error.location.offset, error.location.length), (1, 1));
    assert_eq!(error.expected, [Expected::CharClass(vec![('0', '9')])]);
    let grammar = crate::grammar("S", &[("S", "text", &["🦀ab"])]);
    let error = grammar.parse("test:///literal", "🦀a?").unwrap_err();
    assert_eq!(error.location.offset, 2);
    assert_eq!(error.expected, [Expected::Literal("🦀ab".into())]);
}

#[test]
fn grammar_validation_rejects_missing_rules_and_reversed_ranges() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    assert_eq!(
        builder.build(s).unwrap_err(),
        GrammarError::MissingProduction("S".into())
    );
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    builder.production(s, "bad", vec![Symbol::CharClass(vec![('z', 'a')])]);
    assert_eq!(
        builder.build(s).unwrap_err(),
        GrammarError::ReversedCharacterRange('z', 'a')
    );
}

#[test]
fn shared_graph_stays_small_for_many_ambiguous_derivations() {
    let grammar = grammar("E", &[("E", "pair", &["E", "E"]), ("E", "atom", &["a"])]);
    let forest = grammar.parse("test:///catalan", "aaaaaaaaaa").unwrap();
    assert_eq!(forest.node(forest.root()).alternatives().len(), 9);
    assert!(forest.nodes().len() < 150);
    assert!(forest.has_ambiguity());
    assert!(!forest.has_cycles());
}
