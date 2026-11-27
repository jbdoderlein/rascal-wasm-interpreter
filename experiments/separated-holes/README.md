# Separated repetition types in concrete holes

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Supported behavior

Concrete fragments now accept selected separated repetition types in their holes:

```rascal
(Root) `[<{Item ","}* values>]`
(Root) `[<{Item ","}+ values>]`
```

The element uses the existing type syntax. A separator can be a static string literal or a named syntax type.
String separators use the existing escape decoder. The comparisons include a Unicode escape for the comma.
Context-free holes include the defining grammar's layout around each separator.
The existing fixed grammar remains separate from the visible grammar in a bootstrap module.

A star hole accepts an empty list. A plus hole requires at least one element.
A plus hole can capture a nonempty list from a star production.
The capture uses the declared list production and the captured arguments, as in ConcreteListVariablePattern.
Matching retains separators and layout for reconstruction. Enumeration returns the elements without separators.
Wildcard holes check the same shape and cardinality without introducing a binding.
An incompatible separator produces SyntaxError. Its source offset and length match the reduced JVM case.

The checker pattern also requires a parameterized scalar hole:

```rascal
<KeywordArguments[Expression] keywords>
```

Concrete type resolution now finds that grammar template in the existing definitions.
Parameter expansion accepts explicit root symbols and distinguishes templates from closed instances.
Quotation preparation expands required instances before it inserts hole productions.
A later expansion preserves closed instances and their inserted hole productions.
The parameter expansion bounds and interruption checks remain active.
No new parser backend, grammar store, cache owner, or host interface is introduced.

## Reference evidence

The pinned Rascal.rsc defines separated symbols with Sym.iterSep and Sym.iterStarSep.
SymbolFactory.symbolAST2SymbolConstructor expands context-free separators with layout.
ConcreteListPattern delegates matching to a list pattern with the separator stride.
ConcreteListVariablePattern checks cardinality and wraps captured arguments in the declared regular production.
The reference runner checks the pinned source revision and the evaluator class location.
It copies only the reduced fixture modules to a temporary directory. No upstream source or pin changed.

Nineteen JVM observations match native Rust.
They cover local grammars, named and literal separators, lexical elements in context-free lists,
empty and nonempty captures, plus/star compatibility, wildcard holes, enumeration, reconstruction,
separator rejection, whitespace in the hole type, and escaped separator text.
The fixed-grammar cases use the checker-style function-call pattern with both argument and keyword holes.
They cover nonempty and empty argument lists and reconstruction.

## Executed checks

```sh
python3 experiments/separated-holes/reference.py
cargo check --locked
cargo test --locked --release --test separated_holes --test concrete_syntax --test concrete_cache --test bootstrap_concrete --test checker_grammar_parameters
cargo test --locked --release --lib parameter_expansion_stops_during_specialization
cargo build --locked --release --example checker_probe
cargo fmt --all -- --check
git diff --check
```

Sixteen distinct focused native tests pass.
The related tests check ordinary and fixed grammar selection, prepared pattern reuse, reload,
retained functions, interruption, recovery, and bounded parameter expansion.
A temporary forest inspection test is excluded from this count and removed before the commit.
No full suite, Wasm, browser, gallery, deployment, or checker initialization ran.
Wasm verification remains for the next related-feature checkpoint, under docs/TESTING.md.

## Limits

This increment supports selected context-free hole forms. It does not implement the complete Sym grammar in holes.
Nested separated element symbols, character-class separators, alternatives, and lexical-root hole expansion remain outside the verified subset.
Complete capture source-location parity and all parameterized quotation forms remain unverified.
The generic syntax type resolver outside concrete fragments is unchanged.
The existing ambiguity rejection remains in effect.

## Parameterized concrete function parameters

A function with a concrete parameter resolves its outer type through the
quotation resolver. The new case matches a `KeywordArguments[Expression]`
tree and checks the captured text. The pinned JVM and native Rust give the
same result. The [diagnostic load](checker-load-parameterized-formal.json)
passes the declaration in ComputeType.rsc. It stops in CheckerCommon.rsc.
The temporary load omits one rational declaration.

## Checker preparation

The unchanged original workspace was submitted to checker_probe in prepare mode.
The initial process used 90 million interruption polls, a 30-second timeout, and a 2 GiB address limit.
It aborted when a 956,301,328-byte allocation failed. This is a resource failure, not a language diagnostic.
checker-preparation-initial.json records the exit code and stderr.

A second process used the same poll and time bounds, with a 3 GiB address limit.
It completed after 79,433,604 polls in about 13.5 seconds.
It passed the previous syntax gate at RascalConfig.rsc line 521 and reported Ambiguity for that module.
Temporary inspection of the reachable parse forest located two ambiguous spans:

- Offset 2681, line 71: the else block in rascalMayOverload has both expression and statement parses.
- Offset 5475, line 140: declaration grouping from a configured memo annotation has two parses.

These observations identify parser work. They do not establish the complete cause of the declaration ambiguity.
The temporary inspection test used the original module source and was removed afterward.
No static module source was missing. See checker-preparation.json for the exact command and diagnostic.
This result does not establish module initialization or checker execution.
Earlier native service blockers remain unresolved.
