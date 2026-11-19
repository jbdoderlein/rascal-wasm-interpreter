# Basic language increment

The user requests working basic Rascal programs in the browser.
The immediate acceptance examples include anonymous functions, captured variables, lists, maps, typed and inferred declarations, control flow, and basic data constructors.
Direct grammar declarations remain required work. Module loading is not a prerequisite.

## Closure ownership

Status: confirmed by the user on 2026-11-06.

Use a session-owned store of variable scopes. A scope contains bindings and a reference to its parent scope.
A function retains its defining scope through a scope identifier.
After a command, trace scopes reachable from session bindings, including closures inside collections.
Remove unreachable scopes. This includes cycles from local recursive functions.
Do not collect during evaluation. Active call frames remain valid until the command returns or unwinds.
Reset discards the store and all bindings.
This design does not require shared mutable Rust reference cycles.

The evaluator now implements this ownership design. Closures inside lists, maps, tuples, sets, and constructor fields participate in tracing.
The scope store reuses empty slots. Its allocation can retain the peak slot capacity.
The collector runs after the result becomes display text, when no externally returned runtime handles remain.

## Verification

Use the user's examples and small pinned JVM observations.
Compare lists in order. Compare sets and maps by semantic equality.
Check that updates preserve previous collection values.
Check returned closures, captured variable updates, recursion, scope unwinding, reset, and interruption.
Run the complete browser path after native checks pass.

## Implemented subset

Typed and inferred declarations, anonymous and named functions, nested recursion, returned closures, and captured variable assignment are implemented.
The evaluator supports lists, sets, maps, tuples, exclusive-end integer ranges, membership, indexing, and nested list/map updates.
Control flow includes block-bodied `if`/`else`, `while`, `do`/`while`, `for` with multiple generators and guards, `return`, `break`, and `continue`.
Non-parameterized data declarations support constructor calls, typed bindings, structural equality, and typed wildcard tests.
IO supplies `print` and `println`. String supplies the selected text operations and conversions.
List, Set, and Map supply the selected [collection library operations](STANDARD_LIBRARY.md).

The [REPL document](REPL.md) lists examples and limits.
The [reference report](BASIC_LANGUAGE_REFERENCE.md) records 40 JVM observations.
`tests/basic_reference.rs` compares all 40 cases with Rust values, language error kinds, and the seven recorded error spans.
The production Wasm checks repeat those 40 cases.

## Current checks

226 native tests pass in debug and release builds. Production Wasm passes 764 checks, including the 40 initial reference cases, collection/expression cases, and string/generator cases.
The string/generator checks compare 60 cases and separately check one unsupported exception case and one explicit diagnostic for a JVM null-pointer failure.
The parser Wasm example passes 25 checks. Chromium passes 208 interaction checks with no page errors.
Formatting and Clippy with warnings denied pass.

The ownership review found an assignment-order defect. Assignment now evaluates the right side before selecting the target.
Nested updates follow the reference receiver/index order and update the enclosing collection.
Regression cases cover right-side collection mutation, compound assignment, and an index changed by the right side.
Reference sources: [Statement.java:222](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java#L222) and [Assignable.java:447](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L447).
The bounded ownership review found no collector or frame-restoration defect. This does not establish correctness for all programs.

## Collection and expression increment

The 2026-11-07 increment adds hexadecimal/octal integer literals, Boolean implication/equivalence, collection difference/intersection, set ordering, collection splices, stepped ranges, and Unicode slice reads.
It also adds non-parameterized aliases, retained map/tuple type labels, the empty-parameter void-closure shorthand, single-statement control-flow bodies, assertions, and assignment of statement results.
Nonlocal control flow from block expressions uses an internal transfer result. Existing scope unwinding and between-command collection remain in use.

The user exercise now has 35 complete passing cases and 47 unsupported cases in Rust and production Wasm.
The original source and its 82 JVM results remain unchanged. Newly supported cases are protected in `expected.json`.
See [the selected JVM reference](COLLECTION_EXPRESSIONS_REFERENCE.md) and [the full coverage report](LANGUAGE_EXERCISE.md).

Positive-divisor `mod` is supported. Negative-divisor behavior differs between reference integer representations and is explicitly unsupported in this increment.
This restriction is recorded in the reference case metadata. It is not treated as a matching native result for negative divisors.

## Strings and generator increment

The next 2026-11-07 increment adds string margins, interpolation, all five string templates, collection comprehensions, multiple generators and guards, quantifiers, and reducers.
It uses the existing parser engine, AST evaluator, scope store, and control-flow transfers.
The selected generators bind names, typed names, and wildcards from lists and sets.
Core matching was added in the later matching increment below.

The evaluator follows the pinned scope behavior for captured generator variables and `any` bindings.
Interruption checks cover template loops, generator branches, result evaluation, and AST construction.
See [the reference observations](STRING_GENERATORS_REFERENCE.md) and [the complete exercise report](LANGUAGE_EXERCISE.md).

## Definedness and update increment

The next increment adds postfix definedness, binary fallback, `?=` assignment, target defaults, and list/string slice assignment.
It also adds multiple declarations, escaped names, and `do`/`while`.
It replaces the separate variable/index assignment AST forms with one recursive assignment target.
The existing evaluator, scope store, immutable values, and control-flow results remain in use.

The [new reference suite](DEFINEDNESS_UPDATES_REFERENCE.md) contains 50 cases.
Native Rust and production Wasm match 47 cases and all 19 recorded language-error spans.
Three cases expose internal JVM failures and have separate implementation checks.
Interruption checks confirm that definedness and fallback do not catch an interrupt.

## Field and typed-result increment

Implemented: 2026-11-08. [Decision D9](DECISIONS.md#d9-types-during-expression-evaluation) is confirmed.
Each intermediate result now retains its value and Rascal type.
Declared types control field visibility and available operations. Inferred bindings can widen on assignment.
The existing evaluator, scope store, collector, and browser protocol remain in use.

The REPL supports positional ADT fields, tuple labels, field access, immutable updates, nested field assignments, `is`, `has`, and tuple projections.
Tuple and constructor assignment targets support nested destructuring.
Forward data declarations and later constructor extensions are supported.
Failed destructuring or data extension can leave earlier changes in place, as the reference does.

Native Rust and production Wasm match 49 field value/error targets and all 22 recorded error locations.
One JVM host failure has a separate explicit unsupported-operation check.
A further 23 JVM comparisons check intermediate types, container labels, empty splices, the ADT `node` supertype, and operations on declared `value` bindings.
Chromium checks field access, immutable updates, predicates, projections, and destructuring.
Closure retention and interruption checks include typed tuple and constructor fields.
Plain, binary, and collection recursion reach the existing 64-call resource guard in native and Wasm checks.

See [the field reference](FIELDS_REFERENCE.md) for evidence and limits.
Generic ADTs, keyword fields, advanced patterns, and dispatch remain separate work.

## Collection library increment

Implemented: 2026-11-08. The [standard-library inventory](STANDARD_LIBRARY.md) lists selected List, Map, and Set signatures.
The existing library call path now supports collection operations, conversions, restrictions, ordering, and callbacks.
The selected 102 JVM observations match in native Rust and production Wasm.
Function and constructor parameter matching uses runtime values, as the reference patterns do.
`CallFailed` is a runtime failure for definedness and fallback.
Reference evidence: `TypedVariablePattern.java:99`, `ConstructorFunction.java:236`, and the added library comparisons.
The evaluator, scope store, collector, worker, and host import remain unchanged.
Browser checks cover imports, qualified calls, conversions, callbacks, errors, and interruption recovery.
At that increment, the original complete exercise had 27 passes and 55 unsupported cases.

## Portable library expansion and Content

The next increment adds String operations, Boolean conversions, ADT node inspection, comparator sorting, list conversion, and power sets.
The [standard-library inventory](STANDARD_LIBRARY.md) records the supported signatures.
The [complete source inventory](STDLIB_PORTABILITY.md) covers 479 files, including 183 library modules and 296 tests or examples.
Source metadata does not establish that a module executes in the current runtime.
Source-only modules can still require unsupported language constructs or host services.

The user approved static browser Content under D10.
The default-off `browser-content` feature adds optional display data while preserving ordinary result text.
HTML uses an iframe with no sandbox permissions. Scripts cannot access the REPL document.
The worker, immutable values, scope owner, and collector remain in use.
The [Content guide](CONTENT.md) records build commands and current limits.

## Core matching increment

Implemented: 2026-11-08. The [matching report](MATCHING.md) records supported forms and limits.
Bindings, tuples, lists, sets, splices, positional constructors, and search in conditions and comprehensions are supported.
Native Rust and production Wasm agree with 121 JVM targets and all 35 available error spans.
One exception case has an explicit unsupported check.
The exercise now has 35 passes and 47 unsupported cases. Its source is unchanged.
