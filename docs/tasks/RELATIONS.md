# Relation operations and Salix source checks

Status: complete on 2026-11-15 for the scope below.

## Objective

Add selected relation behavior through the existing typed evaluator.
Execute the unchanged LCS and Index source modules.
Record the remaining Diff and App blockers.

## Changed files

Runtime:

- `src/command.rs`: relation type syntax and canonical type display.
- `src/fields.rs`: projection result types and relation field inspection.
- `src/session.rs`: projection, field, product, selection, and definedness dispatch.
- `src/session/relations.rs`: interruptible collection products, relation projections, and single-key selection.

Checks and evidence:

- `tests/relations.rs`: pinned operations, unchanged source execution, and interrupt/context checks.
- `experiments/relations/`: JVM cases, source fixture, results, environment records, blocker observations, and Salix license.
- `betterrascal/tests/relations.cjs`: shared production Wasm checks.
- `betterrascal/tests/fixtures/relation-cases.json` and `relation-source.json`: copies of the experiment inputs.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: shared test integration.
- `betterrascal/tests/browser.cjs`: five REPL interaction checks.
- `experiments/language-exercise/expected.json`: promote the complete list-relation case.
- Generated exercise coverage, native results, and Wasm comparison records.

Documentation:

- `docs/RELATIONS.md`: semantics, source evidence, limits, and executed results.
- `docs/PLAN.md`: current coverage and next source blockers.
- Generated `docs/LANGUAGE_EXERCISE.md`.
- This task report.

Both ignored browser Wasm artifacts are rebuilt.

## Interface and architecture

No public interface changes.
Use the confirmed generalized parser, AST evaluator, typed results, scopes, and collector.
The pinned JVM confirms that relation types equal the existing set/list types over tuples.
The implementation needs no additional value representation or architecture decision.

## Executed checks

- 53 selected JVM observations pass.
- The JVM source fixture import and both source checks pass.
- All 413 native tests pass with all targets and features.
- Clippy passes with warnings denied. Rust format passes.
- IDE Wasm passes 993 checks. Terminal Wasm passes 1,712 checks.
- Chromium passes 146 checks without page errors.
- LanguageExercise passes 58 complete cases. It reports 24 unsupported cases.
- Native and Wasm exercise results agree, including diagnostics and source locations.
- The source fixture matches the original pinned modules.
- Both Wasm artifacts are identical. Their size is 2,251,938 bytes.
- The reference submodules remain unchanged.

## Unresolved issues

Diff still stops at location types in `vis::Text`.
App stops at its location parameter before its HTTP-specific dependencies can load.
Location values, regex patterns, remaining imported libraries, and the interactive host require further work.
Relation composition, transitive closure, joins, relation products, and multiple-key selection remain unsupported.
See the implementation report for exact limits and reference sources.
