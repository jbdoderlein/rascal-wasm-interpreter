# Rust parser core

Date: 2026-11-06.
Status: implementation of the low-level parser core.
The shared-engine architecture, worker model, and explicit module sources are approved.

## Implemented scope

The Rust crate accepts grammar data at runtime.
Productions contain nonterminal references, literal strings, or character classes.
An empty production denotes epsilon.
Layout occurs through explicit grammar productions. The engine does not discard whitespace automatically.

The parser supports direct and indirect recursion.
It retains distinct alternatives and nullable cycles in a finite graph.
Source spans count Unicode scalar values.
The source object provides explicit conversion from parser offsets to UTF-8 byte offsets.

The crate has no external dependencies.
Both fixed base-grammar data and future user-grammar data can use this engine.
The [grammar module increment](GRAMMAR_MODULES.md) now adds a restricted declaration syntax and lowering.
General Rascal commands and expression evaluation remain incomplete.

## Algorithm and reference mapping

The implementation adapts the reference's expansion, continuation, and shared-result roles.
It is an initial subset, not a complete translation of the Java parser.
It does not use either library from the earlier candidate experiment.

| Rust operation | Reference role |
| --- | --- |
| `expand` | `handleExpects` expands the alternatives of a nonterminal |
| `wait` | Expansion registers continuation edges and reuses existing results |
| `advance` | `moveToNext` advances a production after one result |
| `reduce` | `handleEdgeList` stores alternatives and propagates results to waiting edges |
| Replay of completed results | Nullable and late-edge propagation must reach continuations registered after a reduction |

Reference sources:

- [SGTDBF.java](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java).
- [AbstractContainerNode.java](../rascal/src/org/rascalmpl/parser/gtd/result/AbstractContainerNode.java).
- [Link.java](../rascal/src/org/rascalmpl/parser/gtd/result/struct/Link.java).
- [PositionStore.java](../rascal/src/org/rascalmpl/parser/gtd/location/PositionStore.java).

The Rust implementation uses an explicit agenda and shared calls keyed by nonterminal, input position, and forbidden-production context.
Each call stores waiting continuations and completed spans.
New continuations receive earlier results, including zero-width results.
New result alternatives update the shared node that existing parents already reference.

Result stores now separate forbidden-production contexts.
The implementation does not reproduce Java's optimized prefix sharing or input-position scheduling.
Production prefixes currently retain ordered vectors of shared child identifiers.
No performance equivalence or general complexity improvement is claimed.

## Forest ownership and identity

Each parse owns its input, node vector, and root identifier.
Identifiers link nodes within that vector.
The graph can therefore represent cycles without reference-count ownership cycles.
Dropping the forest releases its storage.
This parser ownership choice does not select the interpreter's closure memory strategy.

A nonterminal node groups a symbol, a source span, and a forbidden-production context.
Its alternatives retain production identity and ordered child identifiers.
Identical alternatives are not inserted twice.
Each registered production has a distinct identity at this layer, even when labels and bodies match.
Grammar lowering must apply Rascal declaration normalization before registration.
Terminal nodes preserve matched literals or characters.

Production and nonterminal identifiers belong to one grammar.
Node identifiers belong to one forest.
Do not transfer identifiers between instances.

The node vector can contain partial results that the final root does not reach.
Ambiguity and cycle queries inspect only nodes reachable from the root.
They do not enumerate individual trees.

This graph is internal parser data.
It is not yet a typed Rascal value or a complete UPTR representation.
In particular, terminal wrappers and grammar attributes still need conversion.

## Source locations and errors

The parser consumes the complete input.
A successful prefix does not establish a successful parse.
Errors identify the source, farthest position, and available terminal expectations.
Line numbers start at one. Columns start at zero.
Positions follow the reference parser's code-point indexing and line-start calculation.

The `Source` API keeps parser offsets distinct from byte offsets.
The browser interface will also need conversion to JavaScript UTF-16 positions where required.
The error type does not yet distinguish incomplete REPL input from other invalid input.

## Verification

Run the native checks from the repository root:

```sh
cargo test --locked --all-targets
cargo test --locked --release --all-targets
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Run the Wasm parser example:

```sh
cargo build --locked --release --target wasm32-unknown-unknown --example parser_probe
node scripts/parser-wasm-smoke.cjs
```

See [the grammar module increment](GRAMMAR_MODULES.md) for the current implemented scope.
The Wasm example tests source preparation as well as the low-level graph.
Clippy and Rust formatting checks form part of the native checks.

The example exports fixed test probes. It does not define the production browser interface.
The Node test checks actual Wasm execution. It does not establish browser UI or worker behavior.
See [the JVM baseline](../experiments/reference/README.md) for reference behavior and recorded source revisions.

## Remaining work

- Broader grammar declarations, modular priorities, and remaining lexical conditions.
- Public parse policy, including Rascal's default ambiguity error.
- Typed trees, UPTR conversion, and concrete-fragment processing.
- Broader Rascal syntax, AST evaluation, and selected libraries.
- Runtime module source messages. The [initial worker REPL](REPL.md), reset, and cooperative interruption are implemented.

These are incomplete features. They are not alternate paths that silently approximate Rascal semantics.
Add restrictions before claiming support for declarations that use them.


## Base-grammar text sequences

The 2026-11-10 [large-module report](MODULE_SEQUENCE_PARSING.md) records a grammar-data performance fix.
Selected text helpers use left recursion to avoid retaining results for every suffix.
The shared engine and its forest interfaces do not change.
