use rascal_wasm_interpreter::{
    Associativity, Condition, Expected, Grammar, GrammarBuilder, GrammarError, NodeId, ParseForest,
    ProductionId, Symbol,
};

fn expression(
    operators: &[&str],
    configure: impl FnOnce(&mut GrammarBuilder, &[ProductionId]),
) -> Grammar {
    let mut builder = GrammarBuilder::new();
    let e = builder.nonterminal("E");
    let mut productions = Vec::new();
    for operator in operators {
        productions.push(builder.production(
            e,
            *operator,
            vec![e.into(), Symbol::literal(*operator), e.into()],
        ));
    }
    builder.production(e, "atom", vec![Symbol::literal("n")]);
    builder.production(
        e,
        "bracket",
        vec![Symbol::literal("("), e.into(), Symbol::literal(")")],
    );
    configure(&mut builder, &productions);
    builder.build(e).unwrap()
}

fn render(grammar: &Grammar, forest: &ParseForest, node: NodeId) -> String {
    let alternatives = forest.node(node).alternatives();
    assert_eq!(alternatives.len(), 1, "Expected one expression derivation.");
    let alternative = &alternatives[0];
    let production = grammar.production(alternative.production);
    match production.label.as_str() {
        "atom" => "n".into(),
        "bracket" => format!("({})", render(grammar, forest, alternative.children[1])),
        operator => format!(
            "({}{}{})",
            render(grammar, forest, alternative.children[0]),
            operator,
            render(grammar, forest, alternative.children[2])
        ),
    }
}

fn parses_as(grammar: &Grammar, input: &str, expected: &str) {
    let forest = grammar.parse("test:///restrictions", input).unwrap();
    assert!(
        !forest.has_ambiguity(),
        "Unexpected ambiguity for {input:?}."
    );
    assert_eq!(render(grammar, &forest, forest.root()), expected);
}

#[test]
fn flat_operator_priorities_and_associativity() {
    let grammar = expression(&["+", "*"], |builder, productions| {
        builder.priority(productions[1], productions[0]);
        for production in productions {
            builder.associativity(Associativity::Left, &[*production]);
        }
    });
    for (input, expected) in [
        ("n+n*n", "(n+(n*n))"),
        ("n*n+n", "((n*n)+n)"),
        ("n+n+n", "((n+n)+n)"),
        ("(n+n)*n", "(((n+n))*n)"),
        ("n*(n+n)", "(n*((n+n)))"),
    ] {
        parses_as(&grammar, input, expected);
    }
}

#[test]
fn right_associativity_groups_the_right_child() {
    let grammar = expression(&["^"], |builder, productions| {
        builder.associativity(Associativity::Right, productions)
    });
    parses_as(&grammar, "n^n^n", "(n^(n^n))");
}

#[test]
fn non_associative_chains_require_brackets() {
    let grammar = expression(&["<"], |builder, productions| {
        builder.associativity(Associativity::NonAssoc, productions)
    });
    assert!(grammar.parse("test:///nonassoc", "n<n<n").is_err());
    parses_as(&grammar, "(n<n)<n", "(((n<n))<n)");
    parses_as(&grammar, "n<(n<n)", "(n<((n<n)))");
}

#[test]
fn priority_relations_are_transitively_closed() {
    let grammar = expression(&["|", "+", "*"], |builder, productions| {
        builder.priority(productions[2], productions[1]);
        builder.priority(productions[1], productions[0]);
        for production in productions {
            builder.associativity(Associativity::Left, &[*production]);
        }
    });
    parses_as(&grammar, "n|n*n", "(n|(n*n))");
    parses_as(&grammar, "n|n+n*n", "(n|(n+(n*n)))");
}

#[test]
fn priority_propagates_through_an_associativity_group() {
    let grammar = expression(&["+", "-", "*"], |builder, productions| {
        builder.associativity(Associativity::Left, &productions[..2]);
        builder.associativity(Associativity::Left, &productions[2..]);
        builder.priority(productions[2], productions[0]);
    });
    parses_as(&grammar, "n-n*n", "(n-(n*n))");
    parses_as(&grammar, "n+n-n", "((n+n)-n)");
}

#[test]
fn overlapping_associativity_groups_are_closed() {
    let grammar = expression(&["+", "-", "|"], |builder, productions| {
        builder.associativity(Associativity::Left, &productions[..2]);
        builder.associativity(Associativity::Left, &productions[1..]);
    });
    parses_as(&grammar, "n+n|n", "((n+n)|n)");
}

#[test]
fn unrestricted_results_cannot_restore_a_forbidden_child() {
    for reverse in [false, true] {
        let mut builder = GrammarBuilder::new();
        let s = builder.nonterminal("S");
        let a = builder.nonterminal("A");
        let b = builder.nonterminal("B");
        let first = builder.production(
            s,
            if reverse { "restricted" } else { "open" },
            vec![a.into()],
        );
        let second = builder.production(
            s,
            if reverse { "open" } else { "restricted" },
            vec![a.into()],
        );
        let restricted = if reverse { first } else { second };
        let forbidden = builder.production(a, "forbidden", vec![Symbol::literal("a")]);
        let allowed = builder.production(a, "allowed", vec![b.into()]);
        builder.production(b, "leaf", vec![Symbol::literal("a")]);
        builder.disallow_child(restricted, 0, forbidden);
        let grammar = builder.build(s).unwrap();
        let forest = grammar.parse("test:///shared-restrictions", "a").unwrap();
        let root = forest.node(forest.root()).alternatives();
        assert_eq!(root.len(), 2);
        let restricted = root
            .iter()
            .find(|alternative| alternative.production == restricted)
            .unwrap();
        let open = root
            .iter()
            .find(|alternative| alternative.production != restricted.production)
            .unwrap();
        assert_ne!(restricted.children[0], open.children[0]);
        let child = forest.node(restricted.children[0]).alternatives();
        assert_eq!(child.len(), 1);
        assert_eq!(child[0].production, allowed);
        assert_eq!(forest.node(open.children[0]).alternatives().len(), 2);
    }
}

#[test]
fn forbidden_nullable_cycle_does_not_leak_through_an_open_result() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let a = builder.nonterminal("A");
    let open = builder.production(s, "open", vec![a.into()]);
    let restricted = builder.production(s, "restricted", vec![a.into()]);
    let cycle = builder.production(a, "cycle", vec![a.into()]);
    let empty = builder.production(a, "empty", vec![]);
    builder.disallow_child(restricted, 0, cycle);
    let grammar = builder.build(s).unwrap();
    let forest = grammar.parse("test:///nullable-restriction", "").unwrap();
    assert!(forest.has_cycles());
    let roots = forest.node(forest.root()).alternatives();
    let restricted_child = roots
        .iter()
        .find(|alt| alt.production == restricted)
        .unwrap()
        .children[0];
    let open_child = roots
        .iter()
        .find(|alt| alt.production == open)
        .unwrap()
        .children[0];
    assert_ne!(open_child, restricted_child);
    let alternatives = forest.node(restricted_child).alternatives();
    assert_eq!(alternatives.len(), 1);
    assert_eq!(alternatives[0].production, empty);
}

fn boundary(condition: Condition, prefix: &str, suffix: &str) -> Grammar {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let rule = builder.production(
        s,
        "text",
        vec![
            Symbol::literal(prefix),
            Symbol::literal("x"),
            Symbol::literal(suffix),
        ],
    );
    builder.condition(rule, 1, condition);
    builder.build(s).unwrap()
}

#[test]
fn positive_and_negative_follow_handle_eof() {
    for (condition, input, suffix, accepted) in [
        (Condition::Follow(vec![('!', '!')]), "x!", "!", true),
        (Condition::Follow(vec![('!', '!')]), "x?", "?", false),
        (Condition::Follow(vec![('!', '!')]), "x", "", false),
        (Condition::NotFollow(vec![('!', '!')]), "x!", "!", false),
        (Condition::NotFollow(vec![('!', '!')]), "x?", "?", true),
        (Condition::NotFollow(vec![('!', '!')]), "x", "", true),
    ] {
        assert_eq!(
            boundary(condition, "", suffix)
                .parse("test:///follow", input)
                .is_ok(),
            accepted
        );
    }
}

#[test]
fn positive_and_negative_precede_handle_bof_and_unicode() {
    for (condition, input, prefix, accepted) in [
        (Condition::Precede(vec![('🦀', '🦀')]), "🦀x", "🦀", true),
        (Condition::Precede(vec![('🦀', '🦀')]), "ax", "a", false),
        (Condition::Precede(vec![('🦀', '🦀')]), "x", "", false),
        (
            Condition::NotPrecede(vec![('🦀', '🦀')]),
            "🦀x",
            "🦀",
            false,
        ),
        (Condition::NotPrecede(vec![('🦀', '🦀')]), "ax", "a", true),
        (Condition::NotPrecede(vec![('🦀', '🦀')]), "x", "", true),
    ] {
        assert_eq!(
            boundary(condition, prefix, "")
                .parse("test:///precede", input)
                .is_ok(),
            accepted
        );
    }
}

#[test]
fn keyword_exclusion_checks_the_complete_symbol_text() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let name = builder.nonterminal("Name");
    builder.production(name, "letter", vec![Symbol::CharClass(vec![('a', 'z')])]);
    builder.production(
        name,
        "more",
        vec![name.into(), Symbol::CharClass(vec![('a', 'z')])],
    );
    let rule = builder.production(s, "identifier", vec![name.into()]);
    builder.condition(rule, 0, Condition::Exclude("if".into()));
    builder.condition(rule, 0, Condition::NotFollow(vec![('a', 'z')]));
    let grammar = builder.build(s).unwrap();
    assert!(grammar.parse("test:///identifier", "if").is_err());
    for input in ["i", "ifx", "else"] {
        assert!(grammar.parse("test:///identifier", input).is_ok());
    }
}

#[test]
fn longest_match_blocks_adjacent_digits_without_blocking_separators() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let number = builder.nonterminal("Number");
    let space = builder.nonterminal("Space");
    builder.production(number, "digit", vec![Symbol::CharClass(vec![('0', '9')])]);
    builder.production(
        number,
        "more",
        vec![number.into(), Symbol::CharClass(vec![('0', '9')])],
    );
    builder.production(space, "empty", vec![]);
    builder.production(space, "space", vec![Symbol::literal(" ")]);
    let pair = builder.production(s, "pair", vec![number.into(), space.into(), number.into()]);
    builder.condition(pair, 0, Condition::NotFollow(vec![('0', '9')]));
    let grammar = builder.build(s).unwrap();
    assert!(grammar.parse("test:///numbers", "12").is_err());
    assert!(grammar.parse("test:///numbers", "1 2").is_ok());
}

#[test]
fn conditions_on_one_occurrence_do_not_filter_another_occurrence() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let a = builder.nonterminal("A");
    let rejected = builder.production(s, "rejected", vec![a.into()]);
    let accepted = builder.production(s, "accepted", vec![a.into()]);
    builder.production(a, "leaf", vec![Symbol::literal("x")]);
    builder.condition(rejected, 0, Condition::Exclude("x".into()));
    let grammar = builder.build(s).unwrap();
    let forest = grammar.parse("test:///condition-context", "x").unwrap();
    assert_eq!(
        forest.node(forest.root()).alternatives()[0].production,
        accepted
    );
    assert!(!forest.has_ambiguity());
}

#[test]
fn condition_failures_retain_the_source_and_condition() {
    let condition = Condition::NotFollow(vec![('!', '!')]);
    let error = boundary(condition.clone(), "", "!")
        .parse("test:///condition-error", "x!")
        .unwrap_err();
    assert_eq!(error.location.source, "test:///condition-error");
    assert_eq!(error.location.offset, 1);
    assert_eq!(error.expected, [Expected::Condition(condition)]);
}

#[test]
fn contradictory_priority_relations_are_explicit_errors() {
    let mut builder = GrammarBuilder::new();
    let e = builder.nonterminal("E");
    let a = builder.production(e, "a", vec![Symbol::literal("a")]);
    let b = builder.production(e, "b", vec![Symbol::literal("b")]);
    builder.priority(a, b);
    builder.priority(b, a);
    assert_eq!(builder.build(e).unwrap_err(), GrammarError::CyclicPriority);
}

#[test]
fn malformed_restriction_positions_and_ranges_are_rejected() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let rule = builder.production(s, "x", vec![Symbol::literal("x")]);
    builder.condition(rule, 1, Condition::Exclude("x".into()));
    assert!(matches!(
        builder.build(s),
        Err(GrammarError::InvalidPosition { .. })
    ));
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let rule = builder.production(s, "x", vec![Symbol::literal("x")]);
    builder.condition(rule, 0, Condition::Follow(vec![('z', 'a')]));
    assert_eq!(
        builder.build(s).unwrap_err(),
        GrammarError::ReversedCharacterRange('z', 'a')
    );
}

#[test]
fn incompatible_relations_and_nesting_targets_are_rejected() {
    let mut builder = GrammarBuilder::new();
    let a = builder.nonterminal("A");
    let b = builder.nonterminal("B");
    let pa = builder.production(a, "a", vec![Symbol::literal("a")]);
    let pb = builder.production(b, "b", vec![Symbol::literal("b")]);
    builder.priority(pa, pb);
    assert_eq!(
        builder.build(a).unwrap_err(),
        GrammarError::MixedRelationHeads
    );
    let mut builder = GrammarBuilder::new();
    let a = builder.nonterminal("A");
    let pa = builder.production(a, "a", vec![Symbol::literal("a")]);
    builder.disallow_child(pa, 0, pa);
    assert_eq!(builder.build(a).unwrap_err(), GrammarError::InvalidNesting);
    let mut builder = GrammarBuilder::new();
    let a = builder.nonterminal("A");
    let pa = builder.production(a, "recursive", vec![a.into(), Symbol::literal("a")]);
    builder.production(a, "a", vec![Symbol::literal("a")]);
    builder.associativity(Associativity::Left, &[pa]);
    builder.associativity(Associativity::Right, &[pa]);
    assert_eq!(
        builder.build(a).unwrap_err(),
        GrammarError::ConflictingAssociativity
    );
}

#[test]
fn an_occurrence_with_all_children_forbidden_has_no_unrestricted_fallback() {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let a = builder.nonterminal("A");
    let parent = builder.production(s, "parent", vec![a.into()]);
    let child = builder.production(a, "child", vec![Symbol::literal("a")]);
    builder.disallow_child(parent, 0, child);
    let grammar = builder.build(s).unwrap();
    assert!(grammar.parse("test:///blocked", "a").is_err());
}

#[test]
fn line_start_conditions_use_the_reference_line_index() {
    for (prefix, accepted) in [
        ("", true),
        ("\n", true),
        ("\r", true),
        ("\r\n", true),
        ("\r\r", true),
        ("😀\n", true),
        ("a", false),
        ("\n ", false),
        ("\u{2028}", false),
        ("\u{0085}", false),
        ("\r\n ", false),
    ] {
        let input = format!("{prefix}x");
        assert_eq!(
            boundary(Condition::BeginLine, prefix, "")
                .parse("test:///line-start", input)
                .is_ok(),
            accepted,
            "{prefix:?}"
        );
    }
}

#[test]
fn string_precede_conditions_match_complete_unicode_prefixes() {
    for (text, prefix, matched) in [
        ("ab", "ab", true),
        ("ab", "zzab", true),
        ("ab", "ba", false),
        ("ab", "a", false),
        ("ab", "b", false),
        ("ab", "", false),
        ("😀a", "😀a", true),
        ("😀a", "a😀", false),
        ("😀a", "a", false),
        ("", "", true),
        ("", "ab", true),
    ] {
        let input = format!("{prefix}x");
        for (condition, accepted) in [
            (Condition::PrecedeText(text.into()), matched),
            (Condition::NotPrecedeText(text.into()), !matched),
        ] {
            assert_eq!(
                boundary(condition, prefix, "")
                    .parse("test:///string-precede", &input)
                    .is_ok(),
                accepted,
                "{text:?}: {prefix:?}"
            );
        }
    }
}
