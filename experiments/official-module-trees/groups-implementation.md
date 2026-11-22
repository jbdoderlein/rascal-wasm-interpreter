# Nested associativity group implementation

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

Nested groups use the existing parser engine and its flat associativity relations.
The reader follows `ParseTree.rsc:350-357`: the outer group replaces inner directions and flattens internal priorities.
Source `assoc` maps to left associativity.
The reader uses an explicit work list. It adds no recursive Rust calls for nested groups.

`Rule.group` now retains the outer group's identity and effective direction.
`Rule.modifier` retains the leaf modifier independently.
Reification emits the normalized wrapper and retains leaf tags, bracket attributes, and associativity attributes.
The compiler derives associativity filters from the wrapper.
It validates and retains leaf attributes as metadata, as `Priorities.extract` does.
The grammar engine, public Rust API, and Wasm host interface remain unchanged.

The comparisons also exposed missing concrete-tree behavior for variables declared as `Tree`.
`ResultFactory.visitAbstractData` selects `ConcreteSyntaxResult` for that reference type.
The runtime now uses grammar labels for `is`, field reads, `has`, and field definedness on those values.
UPTR fields remain accessible when there is no grammar field with that label.
The existing declaration identity keeps source ADTs named `Tree` separate from the built-in tree values.
Field updates and other concrete-tree operations were not extended in this increment.

## Executed checks

The focused native command passes all 28 tests:

```sh
cargo test --locked --release --test checker_grammar_groups --test grammar_module --test runtime_grammar --test fields --test concrete_syntax
```

One additional focused test passes:

```sh
cargo test --locked --release --test checker_grammar_groups production_modifiers_retain_grammar_tags
```

This test checks that adding an associativity attribute retains the existing category tag.
The source rule is `Attributes.rsc::mods2attrs`.
No production code changed between these two runs.
The total is 29 distinct native tests.

All 27 shared JVM cases pass and match native values or diagnostic kinds.
The reference task also ran five JVM-only ambiguity controls and three JVM-only diagnostic controls.
See [groups-report.md](groups-report.md) for commands, source citations, and exact observations.
The shared cases compare full reified productions through Rascal equality, tree shapes, attributes, and successful source ranges.
Native tests also check reader rejection locations, generic-tree fields, and source ADTs with the same name.

The unchanged official grammar was submitted through production workspace preparation:

```sh
python3 experiments/official-module-trees/module-source.py
```

It advances from the group at line 131 to `/*prefer()*/` at line 188, column 4, offset 6235.
The grammar reader still lacks block comments in its own layout rules.
The record uses 731,657 interruption polls from a 10-million-poll limit and reports about 216 ms for preparation.
This is a source preparation blocker. No official Module tree was produced.

Rust formatting and diff checks pass.
The broad native, Wasm, and browser checkpoints were not rerun for this increment.

## Known diagnostic difference

For the non-associative input `n+n^n`, the native engine reports:
`|test:///groups-rejected|(3,1,<1,3>,<1,4>)`.
The JVM reports:
`|test:///groups-rejected|(5,0,<1,5>,<1,5>)`.
Both reject the chain and retain its URI. Their rejection positions differ.
The native value was observed during the initial shared-case comparison.
The input and JVM result remain in `groups-diagnostic-cases.json` and `groups-diagnostic-results.json`.
This is an unresolved conformance difference. It is excluded from the 27 matching cases.
The general parser error-selection behavior was not changed.

## Changed production files

- `src/grammar_module.rs`: group syntax, iterative normalization, and effective group membership.
- `src/grammar_values.rs`: normalized reification, retained attributes, and wrapper-derived filters.
- `src/fields.rs`: generic concrete-tree field behavior and source-ADT identity check.
- `src/session.rs`: grammar-label constructor tests for generic concrete trees.

`tests/checker_grammar_groups.rs` contains the new native checks.
No owned reference source, provenance manifest, or dependency pin changed.
