# Relations and Salix source dependencies

This report records the initial relation increment.
For current multiple-index and wildcard selection, see [the later selection record](../experiments/relation-selection/README.md).
For the current application status, see [the project plan](PLAN.md).

The initial increment adds selected relation operations through the existing typed evaluator.
It does not change the value owner, parser engine, module interface, or browser protocol.

## Supported behavior

- Declare `rel[...]` and `lrel[...]` with typed fields and optional field names.
- Reify these types. `#lrel[int,str]` equals `#list[tuple[int,str]]`.
- Project fields by name or index. For example, `rows<target>` selects a column.
- Read named columns with `rows.target`. Inspect field names with `has`.
- Preserve list order and duplicates. Remove duplicate values from set projections through structural equality.
- Select rows with one scalar or set key. Selection removes the first column.
- Preserve integer position indexing for list relations. Use `rows[{1}]` for selection by an integer key.
- Compute Cartesian products of two ordinary lists or two ordinary sets.
- Interrupt product, projection, and selection loops through the existing interrupt checks.

The JVM confirms the collection representation.
Relations are sets of tuples. List relations are lists of tuples.
The type display uses `rel[...]` or `lrel[...]` for those collection types.
Reified symbols remain `set(tuple(...))` and `list(tuple(...))`.
No separate relation value or storage mechanism is necessary.

Projection preserves distinct selected field names.
Selection constructs its result from unnamed field types, as the reference does.
Direct relation-key matching uses structural equality. Real keys therefore retain their decimal scale.

The reference definedness operation checks relation arity, rather than the presence of a matching row.
For example, `pairs[99]?` returns true for a declared binary relation, even without a matching row.
A list relation uses its runtime arity for this check. An empty list relation produces `UnsupportedSubscriptArity`.
The corresponding empty set relation uses its declared arity and returns true.
Field definedness, such as `rows.target?`, remains an explicit `UnsupportedOperation`, as in the reference.

## Source execution

The tests load unchanged `salix::util::LCS` and compute an edit sequence for `[1,2]` and `[1,3]`.
They also load unchanged `salix::Index`, Core, HTML, and Node.
A test wrapper uses `withIndex` and `render` to construct a document with title `Counter` and body text `7`.
The same wrapper runs in the JVM, native interpreter, and production Wasm.
This check constructs values. It does not execute the script in the document or modify a DOM.

## Remaining Salix blockers

The unchanged Diff import graph still stops at `loc` in `vis::Text`, line 52.
The first parser diagnostic has offset 2460 and length 1 at column 19.
The later list-relation declarations now have supported type syntax, but the module does not yet load.

Further requirements include location values, regex patterns, and the ParseTree and ListRelation dependencies.
App also imports `util::Webserver` and includes HTTP and file operations.
These imports must receive explicit support or an approved source adaptation.
The loader must not ignore them.

Diff and App do not yet execute. The interactive Salix host remains unimplemented.

## Limits at the initial checkpoint

Relation composition, transitive closure, joins, multiple selection keys, and wildcard selection remain unsupported.
Products with relation operands also remain unsupported.
The complete Relation and ListRelation libraries are not available.
Location values and user grammar execution remain separate work.

## Reference and reproduction

Reference Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Reference Salix revision: `3a803dfd11ede584201f43a741a9ef56b62da5c2`.

Sources:

- [Relation type construction](../rascal/src/org/rascalmpl/semantics/dynamic/BasicType.java:367).
- [Relation operations](../rascal/src/org/rascalmpl/interpreter/result/RelationResult.java).
- [List-relation operations](../rascal/src/org/rascalmpl/interpreter/result/ListRelationResult.java).
- [LCS source](../salix-core/src/main/rascal/salix/util/LCS.rsc).
- [Index source](../salix-core/src/main/rascal/salix/Index.rsc).
- [Reference cases](../experiments/relations/cases.json).
- [Source fixture](../experiments/relations/modules/RelationSources.rsc).

Run:

```sh
python3 experiments/relations/run-reference.py
python3 experiments/relations/run-source.py
cargo test --test relations
npm run build --prefix betterrascal
node betterrascal/tests/wasm.cjs
```

The JVM checks require the pinned classes and classpath from the existing reference build.
The source fixture includes the Salix license notice in its experiment directory.

## Executed checks

| Check | Result |
| --- | --- |
| Selected JVM relation cases | 53 pass |
| JVM source fixture | Import and two checks pass |
| Native, all targets and features | 413 tests pass |
| IDE Wasm | 993 checks pass |
| Terminal Wasm | 1,712 checks pass |
| Chromium | 146 checks pass, no page errors |
| LanguageExercise | 58 pass, 24 unsupported |
| Clippy, warnings denied | Pass |
| Rust format | Pass |

LanguageExercise values, diagnostics, source locations, and stopping phases match between native and Wasm runs.
The original exercise source remains unchanged.
The complete `listRelationOperations` case now passes.
The default Wasm artifact contains 2,251,938 bytes. Both browser interfaces use the same artifact.
The `browser-content` feature remains disabled.

The [source blocker observations](../experiments/relations/blockers.json) retain the executed Diff and App probes.
App stops at `loc` in its `webApp` signature, line 133, offset 4124.
These probes do not establish behavior beyond the first diagnostic.
