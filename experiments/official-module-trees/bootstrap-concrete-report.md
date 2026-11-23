# Fixed bootstrap concrete fragments

Date: 2026-11-23.
Reference: Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
This increment follows the completed official Module-tree milestone.
It does not establish checker execution or complete bootstrap support.

## Semantics and implementation

The pinned interpreter selects its fixed Rascal parser for concrete fragments in a marked defining module.
See `semantics/dynamic/Import.java::needBootstrapParser`, `values/RascalFunctionValueFactory.java::bootstrapParsers`,
and `semantics/dynamic/Expression.java::isBootstrapped` in the reference checkout.
Imports do not transfer the flag. Extensions inherit it. Retained closures use their defining scope.
Ordinary `ParseTree.parse` still uses its supplied reified grammar.

The Rust runtime now selects the bundled official grammar for these concrete quotations and patterns.
It converts that source through the existing source and reified-grammar pipeline.
The shared Rust parser executes the resulting grammar. No Java parser or generated Java code is used.
The session stores the fixed grammar data separately from visible user grammar data.
Reset clears that data. Interrupted preparation does not publish a partial cache.
Prepared patterns use the selected grammar identity. Match values remain separate for each invocation.
The implementation adds no parser backend, host ABI, global cache, or module scope.

## Reduced JVM comparisons

The four `bootstrap-concrete-*.rsc` modules and `bootstrap-concrete-cases.json` define 23 observations.
All pass in the pinned JVM, native Rust, and production Wasm.
The reference runner checks the source revision and the loaded evaluator class location.
It uses temporary fixture copies. It does not modify upstream snapshots or pins.

The observations cover:

- Literal quotations, constructor labels, and layout-insensitive literal matching.
- Scalar construction, typed and wildcard holes, and negative matches.
- Mixed Expression/Name holes and empty/nonempty Statement-list holes.
- Reconstruction from captured list holes.
- Concrete function parameters with becomes-patterns and default dispatch.
- Repeated typed holes. The later binding replaces the earlier binding, as in the pinned JVM.
- Fixed grammar selection with an unrelated local Expression grammar.
- Ordinary explicit parsing with local grammars.
- Imported defining scopes and inherited extension flags.
- Captured input URI and source ranges for both operands of `1+2`.

One observation checks the length of a constructed quotation.
These cases do not establish complete source-location parity for constructed quotations.
Three final fixture calls use qualified module names after both a base and its extension are imported.
This avoids the existing imported-clause ordering limit. This increment does not change function dispatch.

## Executed checks

```sh
python3 experiments/official-module-trees/bootstrap-concrete-reference.py
cargo test --locked --release --test bootstrap_concrete --test checker_bootstrap --test concrete_syntax --test dsl_grammar
cargo test --locked --release --test concrete_cache --test dsl_layouts
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/official-module-trees/bootstrap-concrete-wasm.cjs
cargo fmt --all -- --check
git diff --check
```

The final native state passes 22 distinct tests across these six targets.
The new native target contains three tests. Its reference loop covers all 23 observations.
Its lifecycle checks cover interruption during cold fixed-grammar preparation, context preservation, retry, reset, and retained closures after reload.
The other targets check existing bootstrap metadata, ordinary concrete syntax, DSL grammars, layout, and prepared-pattern reuse.

The selected Wasm runner passes 33 new checks and 118 affected existing checks, for 151 total.
`bootstrap-concrete-wasm-results.json` records the counts, elapsed time, memory size, and Node version.
The existing checks now expect `UnsupportedGrammar` for local roots absent from the fixed grammar.
The smoke script includes the new helper for future broader checkpoints.
No full suite, browser, gallery, deployment, or complete checker inventory ran for this increment.
The browser host and runtime protocol did not change.

## Remaining limits

Unknown fixed grammar roots fail explicitly. They do not use the unrelated visible grammar.
The JVM can reject invalid fragments during import. This runtime can reject them when the operation executes.
Equal failure phases are not established.
Broader inline parsing, direct Tree-constructor patterns, and all checker concrete forms remain outside this evidence.
The original checker closure retains its recorded `util::Benchmark::heapDump` preparation blocker.
The next step is to reduce further checker forms and resolve dependencies from observed failures.
