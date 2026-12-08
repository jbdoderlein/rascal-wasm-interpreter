# Parse forests and ambiguity

Date: 2026-11-27.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Supported behavior

`ParseTree::parse` and `ParseTree::parser` accept these keyword parameters:

| Parameter | Behavior |
| --- | --- |
| `allowAmbiguity` | `true` returns a forest with `amb` clusters. `false` throws `Ambiguity(loc, str, str)`. |
| `maxAmbDepth` | Limits the nesting of clusters. The default is 2. `-1` has no limit. |
| `hasSideEffects` | Accepted. Without filters it has no effect. |
| `allowRecovery` | Enables token-boundary recovery in the shared parser. A recovered tree can contain `error` and `skipped` productions. |
| `maxRecoveryAttempts`, `maxRecoveryTokens` | Limit the number of recovery attempts and candidate tokens. Both limits must fit a signed 32-bit integer. |
| `filters` | `{}` is accepted. A nonempty set is an explicit `UnsupportedOperation`. |

A parser value retains the reified grammar and its options.
Call-time keyword arguments do not change this retained configuration.

Inline parsing `[T] e` now returns a forest with an unlimited cluster depth.
The reference `Expression.AsType` calls the parser with `allowAmbiguity=true` and `UNLIMITED_AMB_DEPTH`.
This removes the ambiguity limit of the [inline parsing increment](../inline-parsing/README.md).

`Exception` now declares `Ambiguity(loc location, str nonterminal, str sentence)`.
`catch Ambiguity(...)` catches the exception from `parse` with the default options.

## Tree construction

The forest converter in `src/grammar_values.rs` follows the reference flatteners in `parser/gtd/result/out`.

- `SortContainerNodeFlattener`: a node with several alternatives becomes `amb` with `src`.
  Each alternative is an `appl` with `src`. A reference alternative is one production and one last child.
  Alternatives that differ only before the last child do not count toward the depth limit.
  When the depth budget is zero, only the alternatives of the first group remain.
- `ListContainerNodeFlattener`: a list cluster splits at the last list item.
  A list item with several predecessors starts a sublist cluster. That cluster is one element of the list.
  The alternatives of list clusters and sublist clusters have no `src`. The outer list cluster has `src`.
  The reference computes a location for the list alternatives and then discards it (lines 495–499).
- `UPTRNodeFactory` and `Ambiguous`: without `allowAmbiguity`, the first cluster that the converter builds is thrown.
  Clusters are built innermost first. The location is the `src` of an alternative, or `|unknown:///|` for list clusters.
  The nonterminal is `SymbolAdapter.toString(TreeAdapter.getType(tree), false)`. A nonempty star list prints as a plus list.
  The sentence is the yield of the cluster.

The forest stores lists as right-recursive helper chains.
The converter rebuilds the reference predecessor links of list items from these chains.

`Value::tree_yield` now yields the first alternative of a cluster. All alternatives have the same yield.
`t.src?` on a concrete tree is now true only when the tree sets `src`. The reference `listSources` case requires this.

## Reference evidence

`AmbCases.rsc` and `cases.json` contain 42 cases. `reference.py` runs them with the pinned JVM build.
All 42 JVM observations pass and match native Rust and production Wasm.
The cases cover cluster size, labels, yield, `src` of clusters and alternatives, nested clusters,
`maxAmbDepth` values 0, 1, 2, and -1, list and sublist clusters, word splits, `start[...]` children,
exception location, nonterminal and sentence, origins, inline parsing, and default option values.
Set-valued results are compared as sorted lists or by Rascal equality, not by display order.

## Limits

- The choice of "first" alternative under `maxAmbDepth` depends on internal order.
  The reference documentation calls it a random alternative. Native results can select a different alternative than the JVM.
- When several clusters are nested in different alternatives, the thrown cluster can differ from the JVM for the same reason.
- Cyclic forests remain an explicit `UnsupportedOperation`. The reference returns `cycle` nodes.
- Lists with nullable elements in an ambiguous position are not compared.
- Recovery preserves the parsed prefix and the source of the skipped text. Some recovery alternatives and error-tree operations still differ from the JVM.
- Parse filters remain unsupported.
- The JVM displays constructor names such as `\iter-star-seps` with a backslash. This runtime does not.
  This is a separate value display difference. The cases compare these productions by value.

## Executed checks

```sh
python3 experiments/ambiguity/reference.py
cargo test --locked --release --test ambiguity --test inline_parsing --test bootstrap_concrete
cargo test --locked --release --all-targets --no-fail-fast
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/ambiguity/wasm.cjs
node experiments/inline-parsing/wasm.cjs
python3 scripts/build-site.py
node tests/grammar-playground.cjs
node tests/grammar-playground.cjs --firefox
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
```

The broad native run has three failures. They also fail on the unchanged commit `5578f2e`:
`text_value::tests::unsupported_values_and_resource_limits_are_explicit`,
`language_exercise` (`grammarStartAndBracket`), and `type_subtype` (`reference-only-datetime`).
The first and last expect datetime to be unsupported. The datetime increment made it supported.
Clippy reports ten errors. Nine also occur with `cargo clippy --lib` on `5578f2e`, in `command.rs`, `grammar_module.rs`, and older `grammar_values.rs` code.
The tenth is `items_after_test_module` for functions that already followed the test module in `grammar_values.rs`.
The run on `5578f2e` did not include test targets, so this lint was not observed there.
`node experiments/ambiguity/wasm.cjs` passes 48 checks. `node experiments/inline-parsing/wasm.cjs` passes 29 checks.
