# Concrete pattern and fixed-schema performance

Date: 2026-11-18.
Status: D25 and D26 implemented and verified.

Prepared concrete patterns now reuse successful work within their grammar/source/type context.
Read-only built-in schema lookup now uses one fixed table.
Dynamic grammars, module reloads, retained closures, and current match values retain their existing behavior.
No public API, native binding, Wasm protocol, or dependency changes are required.

## Measured results

| Selected measurement | D24 baseline | Pattern reuse only | Both changes |
| --- | ---: | ---: | ---: |
| Native first-answer median | 36.81 ms | 26.98 ms | 18.19 ms |
| Browser first-answer callback | 47.09 ms | 36.72 ms | 28.48 ms |
| Browser mean across four answer callbacks | 53.38 ms | 36.43 ms | 27.50 ms |

The selected native first answer is about twice as fast as the D24 baseline.
The mean of the selected four browser callbacks is also about twice as fast.
The final browser callback times are 28.48, 24.63, 31.18, and 25.73 ms.
The pattern-only checkpoint isolates the first change from fixed-schema reuse.

Each native/JVM checkpoint uses three fresh processes, with the same seven Content requests.
The final selected JVM first-answer median is 85.48 ms.
The intermediate JVM median is 121.33 ms, compared with 75.71 ms in the D24 batch.
These small fresh-process JVM batches vary substantially. Do not infer a general runtime throughput ratio.

Each unprofiled browser checkpoint contains one fresh context and four answer changes.
The browser times measure worker exchange through response decoding.
They exclude message transport outside the exchange, DOM patching, layout, and paint.
The checkpoints were measured sequentially without concurrent project tests, builds, or profilers.
They are targeted application measurements, not a general benchmark suite.

Browser startup is 7.38 seconds in the final timing run, compared with 7.12 seconds in D24.
The parser memory capacity remains 676,986,880 bytes in this selected browser flow.
Neither change targets cold parser startup or state-table peak memory.

## Implementation boundaries

[D25](CONCRETE_PATTERN_REUSE.md) stores at most 256 successful structural patterns.
Its key includes the actual shared grammar snapshot, source object/span, and resolved syntax/hole types.
A different snapshot or source cannot reuse a stale entry.
Equivalent separately assembled snapshots can miss. This conservative identity policy preserves correctness.
Errors and interruptions are not stored. Every hit checks interruption.
Captures bind each invocation's values. Reset clears the cache.
Concrete expression results are not cached.

[D26](BUILTIN_SCHEMA_REUSE.md) initializes the fixed reification schema table through `OnceLock`.
Read-only checks borrow it. Mutable session/module stores clone it.
The table contains no user declarations, session scopes, or closures.
Session extension and reset behavior pass the added isolation regression.

## Profile check after both changes

Three further actual browser runs record 12 answer callbacks with CPU sampling enabled.
These profiled runs do not contribute to the unprofiled timing claims above.
The earlier interpreter profile records about 658 ms of active sampled execution across 12 callbacks.
The new profile records about 324 ms.

Stacks containing concrete pattern/template preparation fall from about 212 ms to 5.3 ms across those callbacks.
The new figure includes the cache lookup and remaining work inside those functions.
Fixed schema construction no longer appears in the new sampled helper contexts.
Absence from a short sample is not proof of zero execution cost.

Temporary type construction/checks are now the largest recognized remaining owner, at about 28 percent.
Name/import lookup is about 11 percent, compared with about 25 percent before these changes.
Scope collection is about 11 percent of the remaining work. Its absolute cost remains near the earlier few milliseconds per callback.
The owner percentages exclude concrete preparation stacks.
They are sampling estimates and depend on the explicit nearest-owner classification rule.

The next measured candidate is temporary type/signature construction and copying.
This checkpoint does not implement a general type cache or name-resolution cache.

## Verification

The pattern-only checkpoint passes all 546 native tests.
The combined checkpoint passes all 547 native tests.
A subsequent redundant-borrow cleanup passes the four focused reification tests and Clippy.
The cleanup produces exactly the same Wasm bytes as the tested build.

The production terminal Wasm suite passes 2,345 checks. The IDE suite passes 1,625 checks.
Formatting and Clippy pass with the three existing lint categories allowed. No source lint allowances are added.

The actual SpaceTime browser check passes seven checks, including trace selection, Go live, Pause/Run, and close.
All seven native replies match the pinned JVM records in all six checkpoint processes.
All five actual browser event replies match those records.
The established comparison normalizes only unordered payload fields.
Handler IDs, other list order, text, and patch positions remain significant.

The terminal, IDE, Counter, plain QL, and SpaceTime packages contain identical final Wasm bytes.
The final file contains 6,312,582 bytes.
Reference submodule sources and revisions remain unchanged.

## Evidence

- [Commands and checkpoint layout](../experiments/runtime-performance/d25/README.md).
- [Pattern-only native/JVM runs](../experiments/runtime-performance/d25/patterns/native-jvm-comparison.json).
- [Final native/JVM runs](../experiments/runtime-performance/d25/final/native-jvm-comparison.json).
- [Pattern-only browser timing](../experiments/runtime-performance/d25/pattern-browser/browser-results-timing.json).
- [Final browser timing](../experiments/runtime-performance/d25/final-browser/browser-results-timing.json).
- [Actual browser checks](../experiments/runtime-performance/d25/final-browser/standalone-results.json).
- [New interpreter CPU samples](../experiments/runtime-performance/d25/final-profiles/summary.json).
- [Verification commands and hashes](../experiments/runtime-performance/d25/verification.json).
