# Escaped grammar production labels

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

Escaped production labels now retain normalized names in parser productions and public grammar values.
For example, `\real` becomes `real`. Escaped names can contain hyphens.
Fields and production exclusions use unescaped `NonterminalLabel` syntax.
Thus, `Number real` and `Choice!real` are valid. Their escaped forms are invalid.

Reference evidence:

- `stdlib/lang/rascal/syntax/Rascal.rsc:153` defines ordinary and escaped `Name` syntax.
- `stdlib/lang/rascal/syntax/Rascal.rsc:101` uses `NonterminalLabel` for fields and exclusions.
- `stdlib/lang/rascal/syntax/Rascal.rsc:650` defines `NonterminalLabel` without escapes or keyword exclusion.
- `references/rascal/src/org/rascalmpl/semantics/dynamic/Name.java` removes the escape from the semantic name.
- `names-reference-results.json` records 20 passing JVM cases.

The JVM probe checks the checkout revision and the loaded evaluator class location.
It uses `experiments/checker-feasibility/build/classpath.txt`.
Its Java source comes from the existing `experiments/reference/ReferenceProbe.java`.
Compilation uses a temporary directory. The probe does not change the reference build or its pins.

## Changed files

- `src/grammar_module.rs`: accept escaped names, normalize their values, and use field tokens for production exclusions.
- `tests/checker_grammar_names.rs`: compare runtime values with JVM records and check grammar preparation and invalid labels.
- `experiments/official-module-trees/names-cases.json`: reduced input commands and expected results.
- `experiments/official-module-trees/names-reference.py`: JVM comparison command.
- `experiments/official-module-trees/names-reference-results.json`: JVM observations.
- `experiments/official-module-trees/names-reader.rs`: independent rules-only diagnostic probe.
- `experiments/official-module-trees/names-reader-results.json`: diagnostic result, source hash, and original source position.
- `experiments/official-module-trees/names-report.md`: this report.

## Executed checks

All 20 JVM cases pass:

```sh
python3 experiments/official-module-trees/names-reference.py
```

All 34 selected native release tests pass:

```sh
cargo test --release --test checker_grammar_names --test grammar_module --test runtime_grammar --test grammar_interruption --test dsl_grammar --test dsl_reification
```

The comparisons include complete reified lexical productions, public tree labels, field symbols, field access, and field source ranges.
Rascal equality checks the definitions. Collection display order does not affect the result.
The tests also check exclusion rejection, invalid declarations, and malformed escapes.
Rust formatting checks and `git diff --check` pass.

Invalid command syntax retains the existing native `UnsupportedSyntax` diagnostic.
The JVM reports `ParseError` for these declarations.
The tests check rejection and source identity. They do not claim equal declaration error positions.
For rejected parse input, native Rust reports `ParseError` at the supplied input URI and offset zero.
The JVM exposes this parse failure as `Throw`.

## Next grammar reader blocker

The independent probe replaces only the annotated module header in memory.
It retains every subsequent official grammar rule.
The probe stops during grammar preparation at the complemented class after `!>>` in `ConcretePart`:

```rascal
!>> ![`\<\>\\\n]
```

The original position is line 39, column 50, offset 1501.
The diagnostic specimen position is line 26, column 50, offset 816.
The reader currently accepts an ordinary class or string as the operand at this position.
It rejects the `!` that starts the complemented class.
This blocker remains unchanged.

The probe used 16,742 interruption polls from a limit of 60,000,000.
Preparation stopped after approximately 6 ms in this run. Peak memory was not measured.
The source SHA-256 is `bde78be0fa4452b76f449cd022005ec47ec3ef9cf42e6acc461511e3b989d642`.
To repeat the probe, compile `names-reader.rs` with `rustc --edition=2021 -O`.
Supply the release dependency directory and its `rascal_wasm_interpreter` and `serde_json` libraries.
Run the temporary executable from the repository root.

## Limits and interfaces

No shared type, public API, or runtime value interface changed.
No upstream snapshot or revision changed. No commit or push was made.
No Wasm or browser check was executed for this change.
The rules-only probe does not produce a public official Module tree.
Bootstrap semantics and public Module-tree reference probes remain separate work.
