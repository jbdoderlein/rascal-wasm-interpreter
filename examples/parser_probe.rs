//! Fixed validation exports. These functions do not define a production ABI.

use rascal_wasm_interpreter::{Expected, GrammarBuilder, NodeKind, Position, Span, Symbol};

// Check the graph directly. Do not expand the forest into trees.
#[no_mangle]
pub extern "C" fn probe_left_recursion() -> u32 {
    let mut builder = GrammarBuilder::new();
    let a = builder.nonterminal("A");
    let recursive = builder.production(a, "recursive", vec![a.into(), Symbol::literal("a")]);
    let base = builder.production(a, "base", vec![Symbol::literal("a")]);
    let grammar = builder.build(a).unwrap();
    let Ok(forest) = grammar.parse("probe:left", "aaaa") else {
        return 0;
    };
    let mut current = forest.root();
    for end in (2..=4).rev() {
        let node = forest.node(current);
        let alternatives = node.alternatives();
        if node.span != (Span { start: 0, end }) || alternatives.len() != 1 {
            return 0;
        }
        let alternative = &alternatives[0];
        if alternative.production != recursive || alternative.children.len() != 2 {
            return 0;
        }
        let terminal = forest.node(alternative.children[1]);
        if terminal.span
            != (Span {
                start: end - 1,
                end,
            })
            || !matches!(&terminal.kind, NodeKind::Literal(text) if text == "a")
        {
            return 0;
        }
        current = alternative.children[0];
    }
    let node = forest.node(current);
    let alternatives = node.alternatives();
    u32::from(
        node.span == (Span { start: 0, end: 1 })
            && alternatives.len() == 1
            && alternatives[0].production == base
            && alternatives[0].children.len() == 1
            && !forest.has_ambiguity()
            && !forest.has_cycles(),
    )
}

#[no_mangle]
pub extern "C" fn probe_ambiguity() -> u32 {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    // Equal labels and bodies must still retain separate production IDs.
    let first = builder.production(s, "same", vec![Symbol::literal("a")]);
    let second = builder.production(s, "same", vec![Symbol::literal("a")]);
    let grammar = builder.build(s).unwrap();
    let Ok(forest) = grammar.parse("probe:ambiguity", "a") else {
        return 0;
    };
    let alternatives = forest.node(forest.root()).alternatives();
    u32::from(alternatives.len() == 2
        && [first, second].iter().all(|id| alternatives.iter().filter(|alt| {
            alt.production == *id && alt.children.len() == 1
                && matches!(&forest.node(alt.children[0]).kind, NodeKind::Literal(text) if text == "a")
        }).count() == 1)
        && forest.has_ambiguity()
        && !forest.has_cycles())
}

#[no_mangle]
pub extern "C" fn probe_empty_alternatives() -> u32 {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let first = builder.production(s, "same", vec![]);
    let second = builder.production(s, "same", vec![]);
    let grammar = builder.build(s).unwrap();
    let Ok(forest) = grammar.parse("probe:empty", "") else {
        return 0;
    };
    let root = forest.node(forest.root());
    let alternatives = root.alternatives();
    u32::from(
        root.span == (Span { start: 0, end: 0 })
            && alternatives.len() == 2
            && [first, second].iter().all(|id| {
                alternatives
                    .iter()
                    .filter(|alt| alt.production == *id && alt.children.is_empty())
                    .count()
                    == 1
            })
            && forest.has_ambiguity()
            && !forest.has_cycles(),
    )
}

#[no_mangle]
pub extern "C" fn probe_binary_nullable_cycle() -> u32 {
    let mut builder = GrammarBuilder::new();
    let a = builder.nonterminal("A");
    let binary = builder.production(a, "binary", vec![a.into(), a.into()]);
    let empty = builder.production(a, "empty", vec![]);
    let grammar = builder.build(a).unwrap();
    let Ok(forest) = grammar.parse("probe:cycle", "") else {
        return 0;
    };
    let root_id = forest.root();
    let root = forest.node(root_id);
    let alternatives = root.alternatives();
    u32::from(
        root.span == (Span { start: 0, end: 0 })
            && alternatives.len() == 2
            && alternatives
                .iter()
                .any(|alt| alt.production == empty && alt.children.is_empty())
            && alternatives
                .iter()
                .any(|alt| alt.production == binary && alt.children == [root_id, root_id])
            && forest.has_cycles()
            && forest.has_ambiguity(),
    )
}

// Bits: 1 = production and literal, 2 = scalar span, 4 = source and UTF-8 length.
// Invalid Unicode scalar values return zero before grammar construction.
#[no_mangle]
pub extern "C" fn probe_runtime_literal(codepoint: u32) -> u32 {
    let Some(character) = char::from_u32(codepoint) else {
        return 0;
    };
    let text = character.to_string();
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let production = builder.production(s, "runtime", vec![Symbol::literal(&text)]);
    let grammar = builder.build(s).unwrap();
    let Ok(forest) = grammar.parse("probe:unicode", &text) else {
        return 0;
    };
    let root = forest.node(forest.root());
    let alternatives = root.alternatives();
    let mut mask = 0;
    if alternatives.len() == 1
        && alternatives[0].production == production
        && alternatives[0].children.len() == 1
    {
        let terminal = forest.node(alternatives[0].children[0]);
        if matches!(&terminal.kind, NodeKind::Literal(value) if value == &text) {
            mask |= 1;
        }
        if terminal.span == (Span { start: 0, end: 1 }) && root.span == (Span { start: 0, end: 1 })
        {
            mask |= 2;
        }
    }
    if forest.source().name() == "probe:unicode"
        && forest.source().text() == text
        && forest.source().len() == 1
        && forest.source().byte_offset(1) == Some(character.len_utf8())
    {
        mask |= 4;
    }
    mask
}

#[no_mangle]
pub extern "C" fn probe_invalid_offset() -> u32 {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    builder.production(s, "text", vec![Symbol::literal("🦀\nλ!")]);
    let grammar = builder.build(s).unwrap();
    // The error follows three scalars, seven UTF-8 bytes, and four UTF-16 units.
    let Err(error) = grammar.parse("probe:invalid", "🦀\nλ?") else {
        return 0;
    };
    let location = &error.location;
    if location.source != "probe:invalid"
        || location.offset != 3
        || location.length != 1
        || location.begin != (Position { line: 2, column: 1 })
        || location.end != (Position { line: 2, column: 2 })
        || error.expected != [Expected::Literal("🦀\nλ!".into())]
    {
        return 0;
    }
    let Err(eof) = grammar.parse("probe:eof", "🦀\nλ") else {
        return 0;
    };
    let location = &eof.location;
    u32::from(
        location.source == "probe:eof"
            && location.offset == 3
            && location.length == 0
            && location.begin == (Position { line: 2, column: 1 })
            && location.end == location.begin
            && eof.expected == error.expected,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_probes() {
        assert_eq!(probe_left_recursion(), 1);
        assert_eq!(probe_ambiguity(), 1);
        assert_eq!(probe_empty_alternatives(), 1);
        assert_eq!(probe_binary_nullable_cycle(), 1);
        assert_eq!(probe_invalid_offset(), 1);
        assert_eq!(probe_grammar_source(), 1);
        assert_eq!(probe_restriction_context(), 1);
    }

    #[test]
    fn runtime_scalars() {
        for character in ['a', 'λ', '🦀', '\0', '\u{10ffff}'] {
            assert_eq!(probe_runtime_literal(character as u32), 7);
            assert_eq!(probe_source_runtime_literal(character as u32), 1);
        }
        for codepoint in [0xd800, 0xdfff, 0x110000, 0xffffffff] {
            assert_eq!(probe_runtime_literal(codepoint), 0);
        }
    }
}

// Prepare Rascal grammar source and parse an expression through the same engine.
#[no_mangle]
pub extern "C" fn probe_grammar_source() -> u32 {
    use rascal_wasm_interpreter::prepare_grammar_module;
    let source = include_str!("Example/Expressions.rsc");
    let Ok(module) = prepare_grammar_module("probe:grammar", source) else {
        return 0;
    };
    let Ok(forest) = module.parse("Expr", "probe:expression", "1 + 2 * 3") else {
        return 0;
    };
    let alternatives = forest.node(forest.root()).alternatives();
    if alternatives.len() != 1 || forest.has_ambiguity() {
        return 0;
    }
    let root = &alternatives[0];
    if module.grammar().production(root.production).label != "add" || root.children.len() != 5 {
        return 0;
    }
    let right = forest.node(root.children[4]).alternatives();
    u32::from(
        right.len() == 1 && module.grammar().production(right[0].production).label == "multiply",
    )
}

// The host supplies the terminal. The Wasm module prepares fresh source at runtime.
#[no_mangle]
pub extern "C" fn probe_source_runtime_literal(codepoint: u32) -> u32 {
    use rascal_wasm_interpreter::prepare_grammar_module;
    let Some(character) = char::from_u32(codepoint) else {
        return 0;
    };
    let source = format!("module FromHost lexical Token = \"\\U{codepoint:06x}\";");
    let Ok(module) = prepare_grammar_module("probe:runtime-grammar", source) else {
        return 0;
    };
    let Ok(forest) = module.parse("Token", "probe:runtime-input", character.to_string()) else {
        return 0;
    };
    u32::from(
        forest.node(forest.root()).span == (Span { start: 0, end: 1 }) && !forest.has_ambiguity(),
    )
}

#[no_mangle]
pub extern "C" fn probe_restriction_context() -> u32 {
    let mut builder = GrammarBuilder::new();
    let s = builder.nonterminal("S");
    let a = builder.nonterminal("A");
    let open = builder.production(s, "open", vec![a.into()]);
    let restricted = builder.production(s, "restricted", vec![a.into()]);
    let excluded = builder.production(a, "excluded", vec![Symbol::literal("a")]);
    let allowed = builder.production(a, "allowed", vec![Symbol::literal("a")]);
    builder.disallow_child(restricted, 0, excluded);
    let grammar = builder.build(s).unwrap();
    let Ok(forest) = grammar.parse("probe:context", "a") else {
        return 0;
    };
    let root = forest.node(forest.root()).alternatives();
    let Some(open) = root.iter().find(|alt| alt.production == open) else {
        return 0;
    };
    let Some(restricted) = root.iter().find(|alt| alt.production == restricted) else {
        return 0;
    };
    let limited = forest.node(restricted.children[0]).alternatives();
    u32::from(
        root.len() == 2
            && open.children[0] != restricted.children[0]
            && forest.node(open.children[0]).alternatives().len() == 2
            && limited.len() == 1
            && limited[0].production == allowed,
    )
}
