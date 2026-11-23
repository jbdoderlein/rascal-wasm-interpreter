# Shared immutable value storage

Updated: 2026-11-18.
Status: implemented under confirmed D23.

## Representation

Lists, sets, maps, tuples, node children, constructor fields, and keyword maps use shared payloads.
`src/shared.rs` owns each payload through `Arc`.
Cloning a payload increments its reference count.
A mutable operation uses `Arc::make_mut` to copy a shared payload before changing it.
Nested values retain their own shared payloads. An update therefore copies the affected containers along its path.
An owned iterator consumes unique storage directly. If the storage is shared, it copies the container before consuming it.

Scalar representations and callable identities retain their existing forms.
This increment does not add persistent hash maps or change map/set iteration order.
The data structures still use vectors for collection entries.
Runtime grammar definition maps and matcher subject arrays also use the shared storage.
A later grammar declaration cannot mutate a retained grammar value.

## Semantics

Storage sharing is not Rascal reference equality.
Value equality still uses the existing comparison rules, including callable comparison and numeric-kind behavior.
Updates preserve independent values even when their initial payloads are shared.
Aliases, nested field assignments, collection keys, concrete syntax, and visit results retain the same behavior.
Reference sources include the pinned `ConstructorResult.fieldUpdate`, `ListResult`, `MapResult`, and `Expression.QualifiedName.interpret`.
The pinned variable lookup returns the existing value Result. It does not recursively copy the value.

The session still owns scopes.
Shared containers can retain closures that refer to scope IDs.
The tracing collector traverses those containers and retains the closures' defining scopes.
No scope reference-counting scheme replaces the confirmed collector.

## Interfaces

The representation changes are internal.
The Session interface, Wasm exports, browser messages, Content protocol, and displayed values retain their formats.
Payload constructors convert owned vectors and maps to shared storage at their construction boundary.
Collection, field, matching, traversal, grammar, reification, and library code use the same semantic operations.

## Verification

`tests/shared_values.rs` checks nested constructor, list, map, tuple, set, and visit updates.
It also checks retained closures after another shared container is changed and discarded.
Existing reference suites check field operations, equality, patterns, generic types, grammar snapshots, and captured scopes.
The integrated native release suite passes 540 tests with all features enabled.
The terminal Wasm suite passes 2,345 checks. BetterRascal passes 1,625 Wasm checks.
The selected actual SpaceTime browser sequence passes with the original Salix client and graph widget.
See [the performance report](PERFORMANCE.md) for measured callback times and remaining costs.

## Memo cache roots

Updated: 2026-11-23 under the approved memo ownership extension.
The session owns memo entries in Scopes. Each cache holds a weak function owner.
A reachable function makes its cached argument and result values part of the trace.
The collector visits each function's cache once. It removes caches with unreachable owners before it frees scopes.
This retains captured argument and result scopes without preserving unreachable self-key cycles.
Reset drops the store. Reload gives new function instances separate caches and preserves caches of retained old functions.
See [the memo checks](../experiments/memo/README.md).
