# Module layouts and keyword exclusion

Status: source is stable for native and Wasm application builds.
No commit was created.

## Implemented behavior

Grammar preparation retains the defining module and its layout dependencies for each declaration.
The existing shared parser still parses the combined declarations.
Layout selection occurs before production lowering and reification.

A local nonmanual layout overrides imported layouts.
Imports expose layout directly, including the imported module's extension ancestors.
An import does not expose layouts from further imports.
Inherited productions retain their defining module's layout.
Start wrappers use the layout of their defining module.
New REPL declarations retain the context of imported grammar productions.

The pinned generator permits multiple active layouts in one module and selects one arbitrarily.
The implementation accepts that case and selects the first active definition in the prepared source.
It does not add an ambiguity rejection.
The bounded JVM case selects the same definition.
A layout tagged `@manual` remains available but does not become the automatic layout.

Keyword declarations retain the `keywords` symbol.
`Identifier class \ Prim` retains
`conditional(label("class",lex("Identifier")),{delete(keywords("Prim"))})`.
Preparation resolves the exact keyword strings to the existing text exclusion conditions.
The supported keyword language consists of literal alternatives.
Other keyword production forms fail explicitly.
General nonterminal-language subtraction remains unsupported.

A local binding with `callable_declaration == false` stops imported function overload collection.
Only named callable declarations enter the imported overload candidate set.
This preserves local function-valued variable shadowing.

The source diagnostic mapping still uses original module sources and Unicode scalar offsets.
A dependency test checks the original URI, offset, length, line, and column.

## Reference evidence

Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

Relevant reference sources:

- `references/rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Layout.rsc`:
  `activeLayout`, `layouts`, and the manual-layout test.
- `references/rascal/src/org/rascalmpl/library/Grammar.rsc`:
  `dependencies`.
- `references/rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Productions.rsc`:
  keyword declaration conversion.
- `references/rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Symbols.rsc`:
  unequal-symbol conversion.

Run the comparison with:

```sh
python3 experiments/spacetime-dsls/layout-reference.py
```

All 37 observations pass in the pinned JVM and Rust.
The cases check spaces, comments, local overrides, imports, extension ancestors,
indirect imports, manual layout, multiple local layouts, reified production definitions,
start definitions, keyword definitions, and exact keyword exclusion.

The runner uses the existing checker classpath and ReferenceProbe helper.
Generated files use the ignored `experiments/spacetime-dsls/build/layouts/` directory.

## Changed files

Production files changed for this increment:

- `src/grammar_module.rs`
- `src/grammar_values.rs`
- `src/restrictions.rs`
- `src/session/modules.rs`
- `src/session/runtime_grammar.rs`

New test and comparison files:

- `tests/dsl_layouts.rs`
- `experiments/spacetime-dsls/layout-cases.json`
- `experiments/spacetime-dsls/layout-reference-results.json`
- `experiments/spacetime-dsls/layout-reference.py`
- `experiments/spacetime-dsls/layout-modules/*.rsc`
- `experiments/spacetime-dsls/layout-report.md`

## Interface changes

The internal grammar environment stores structured entries instead of bare declaration strings.
Each entry contains declaration text, a module name, and layout dependencies.
The internal grammar reader accepts explicit declaration contexts.
Each prepared declaration retains its selected layout.

`SyntaxType` has the internal `Keywords(String)` variant.
The public `Condition` enum has
`ExcludeKeywords { name: String, words: Vec<String> }`.
No parser algorithm, host interface, source-loading protocol, or new dependency was added.

## Executed checks

Passed:

- 37 pinned JVM observations and the matching Rust comparison.
- 206 library tests.
- 5 DSL layout tests, including original diagnostic ranges and local callable shadowing.
- 5 DSL grammar tests, including the unchanged owned Logo grammar.
- 2 DSL math tests.
- 5 runtime grammar tests.
- 6 grammar interruption tests.
- 14 grammar module tests.
- 4 imported dispatch tests.
- 5 Salix prerequisite tests.
- The composition test.
- The private-types test.
- Native compilation and Wasm compilation.
- Whitespace checks for the changed files.

Separate observed failures:

- `tests/modules.rs::unsupported_imports_and_flags_fail_without_executing_the_command`
  still expects a now-supported module construct to fail.
  The module suite passes 18 other tests.
- `tests/dsl_prerequisites.rs::gallery_prerequisites_match_the_pinned_jvm`
  stops at `generator-shadows-constructor` with the collection pattern-type diagnostic.
  Two other tests in that suite pass.

These failures were reported to the coordinator.
Their files remain unchanged by this task.

Whole-application startup, QL reply comparison, and browser qualification remain coordinator checks.
The bounded grammar checks do not establish complete MetaLogo or Kata execution.
