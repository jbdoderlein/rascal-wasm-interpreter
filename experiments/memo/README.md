# Function memoization

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Supported declarations

Named module functions can use these forms:

```rascal
import util::Memo;

@memo
int square(int x) = x * x;

@memo={expireAfter(minutes=5),maximumSize(500)}
int expensive(int x) = square(x);
```

Bare and textual memo tags use the reference defaults: one hour of idle time and no size limit.
An expression tag evaluates its configuration when the function is declared.
The unchanged util::Memo source supplies expireAfter and maximumSize constructors.
A single configuration constructor or a set is accepted.
Explicit seconds take precedence over minutes, which take precedence over hours.
Nonpositive time and size limits disable the corresponding limit.
Multiple configurations for the same limit are explicitly unsupported.
Tagged REPL function declarations are not added by this increment. Use a module source.

Only successful results enter the cache, including void results.
Exceptions, failed alternatives, and interrupted calls do not enter it.
Cache keys distinguish integer and real values. Sets and maps use semantic collection equality.
Explicit keyword arguments belong to the key. Omitted keyword defaults are not inserted into that key.
A hit returns the cached result without evaluating defaults, guards, or the function body again.
The current callable-key equality limitations still apply, including unsupported parser-function comparisons.

## Pinned source behavior

NamedFunction.java evaluates the tag and configures timeout and capacity.
RascalFunction.java checks its cache before binding parameters, then stores successful results.
ExpiringFunctionResultCache.java compares positional values and the explicit keyword map.
Its idle timer uses whole seconds. Nonpositive limits disable expiration or capacity enforcement.
The JVM uses Caffeine with soft values and soft parameter references.

The reference has an observable varargs asymmetry.
It looks up unpacked arguments, then stores the packed varargs list.
For the fixture's effectful block function, the sequence of calls with `(1,2)`, `([1,2])`, and `(1,2)` produces `1:1:2:2`.
The final number is the body execution count. The Rust implementation matches this observation.
A store that finds an existing entry preserves that entry.
The active Rascal call can still return its newly computed result, as the pinned block-return path does.
This is recorded as a reference implementation issue. No source snapshot was changed.

## Ownership and expiration

The user approved session-owned caches and collector integration on 2026-11-23.
Scopes owns the cache store as part of the session.
Each cache has a weak function owner. Its allocation address supplies the identity while that weak reference exists.
Functions do not own their cache entries through Rust reference counting.
This avoids a strong ownership cycle when a key or result contains the owning function.

The collector starts from its existing scope and Content roots.
When it reaches a function, it traces that function's cached keys and results once.
It then removes caches whose owners were not reached.
Cached closures therefore retain their defining scopes without making every cache a permanent root.
New functions after reload have new caches. Retained old functions keep theirs. Reset removes all caches.
Expired entries are removed during cache use and collection.

The store uses a bounded least-recently-used queue and the approved monotonic clock, in whole-second units.
It does not reproduce Caffeine's admission policy or JVM soft-reference eviction under memory pressure.
The reference API does not promise which bounded entry survives. Exact backend eviction parity is not established.
No global capacity is imposed on functions without a configured size limit.
No new host function, browser protocol, library snapshot, or parser backend was added.

## Executed checks

```sh
python3 experiments/memo/reference.py
cargo test --locked --release --test memo
cargo test --locked --release --lib session::memo
cargo test --locked --release
cargo test --locked --release --lib cached_argument_closures_keep_their_scope_alive
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/memo/wasm.cjs
cargo build --locked --release --example checker_probe
cargo fmt --all -- --check
git diff --check
```

Seventeen reduced JVM observations pass and match native Rust and production Wasm.
The runner checks the pinned revision and loaded evaluator class location.
The fixtures cover hits, distinct keys, explicit keywords, default effects, exceptions, void results, size limits, numeric kinds, collection keys, retained result closures, configuration expressions, varargs, and backtracking.

The broad native run passed 634 tests with default Cargo features.
It was required because function calls and scope collection changed.
The native suite includes memo reload, Reset, interruption, and recovery tests.
Four unit checks cover configuration units, idle expiration, capacity, and an unreachable self-key cycle.
One further focused unit test then passed for a closure retained only as a cache argument.
The broad suite was not repeated for that test-only addition.
The old unsupported-tag test now uses an unknown tag instead of memo.
The broad suite regenerated an unrelated timing report. Its timing-only changes were discarded.

Thirty-eight selected Wasm checks pass.
They include the JVM cases, retained functions after reload, Reset, interruption, recovery, and expiration driven by a controlled monotonic clock.
The smoke script includes the memo helper for future wider checkpoints.
No full Wasm suite, browser, application gallery, or deployment ran.
The existing SpaceTime prepared-copy memo removal remains unchanged until its application checkpoint.

## Checker preparation

The bounded probe uses the unchanged original checker workspace.
Its limits were 60 million interruption polls, 30 seconds, and 2 GiB address space.
It completed after 57,927,230 polls in about 12.1 seconds.
checker-preparation.json records the new syntax blocker:
`map[MODID,datetime] moduleLastModified` in CheckerCommon.rsc at line 99, column 24.
The configured memo tag no longer blocks preparation.
No checker initializer or type-checking call ran. Manifest reading and other previously recorded dependencies remain unresolved.
