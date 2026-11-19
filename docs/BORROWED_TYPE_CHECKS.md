# Avoid temporary call and value types

Date: 2026-11-18.
Decision: [D27](DECISIONS.md#d27-avoid-temporary-call-and-value-types), confirmed by the user.

## Implementation

The interpreter retains its existing type representation.
This increment removes temporary ownership and wrappers where the existing types can be borrowed.
It does not introduce a type cache, interning, or shared recursive type storage.

Function argument preparation now borrows the input slice for fixed-arity calls and already-packed varargs.
It allocates a packed argument list only when packing is required.
Open caller parameters still receive fresh names before inference.
That renaming makes an owned argument copy when the argument types must change.
The call restores open parameter names on its result as before.

Static type inference uses the existing formal and actual argument types directly.
It preserves the tuple subtype precheck and reverse-order field matching.
This avoids allocating formal and actual tuple wrappers and repeatedly copying their fields.
Native functions still require a static signature match.
Ordinary Rascal functions retain the existing dynamic matching path after a static mismatch.

Closed declared return types without overload normalization are borrowed during the result check.
The result receives an owned type only when it is returned successfully.
Open result types still collect bounds, apply current bindings, and substitute parameters.
No return check is removed.

Nominal datatype checks compare the existing name and type arguments directly.
A single-function value can compare its existing signature directly.
The common signature comparator retains exact equality and the reference overlap rule.
Nested missing-value checks remain recursive.
Single-function type construction also avoids an intermediate vector and a second signature copy.
Overloaded callable handling retains its existing path.
Empty substitutions still normalize overloaded signatures. The borrowed paths detect nested overloads and retain that normalization.

## Reference and regression checks

`AbstractFunction.bindTypeParameters` in the pinned interpreter renames open caller parameters before matching.
It permits ordinary function dispatch to continue after an unsuccessful static match.
The existing generic, open function result, imported dispatch, and subtype comparison suites remain required checks.

The new tests exercise generic forwarding, already-packed and unpacked varargs, current datatype arguments, and callable overlap.
They also verify a declared return error after mixed numeric generic inference.
The type comparator test preserves exact identity for a raw intermediate signature with a bottom tuple.

The pinned JVM confirms the new valid callable and generic wrapper cases.
A separate observation records that the JVM rejects constructing a bottom-tuple function signature.
That observation is excluded from the supported callable comparison.
This increment preserves the existing intermediate type representation. It does not claim new support for that source form.

Sources:

- [Argument preparation and result checks](../src/session/functions.rs).
- [Value matching and type construction](../src/value.rs).
- [Function signature subtype comparison](../src/types.rs).
- [New pinned JVM cases](../experiments/runtime-performance/d27/reference/results.json).
- [Separate bottom-signature observation](../experiments/runtime-performance/d27/reference/bottom-signature-results.json).

## Measured result

Three fresh native processes per checkpoint execute the selected SpaceTime answer and six other Content requests.
The native first-answer median changes from 17.85 ms to 16.44 ms, an improvement of about 8 percent.
The baseline first-answer samples are 17.46, 17.89, and 17.85 ms.
The final samples are 15.97, 16.55, and 16.44 ms.
These small batches establish a targeted improvement, not a general language throughput ratio.
The final JVM first-answer median is 78.98 ms. The baseline JVM median is 60.69 ms.
Fresh-process JVM timings vary substantially. Do not attribute that variation to this Rust change.

The final unprofiled browser callbacks take 25.61, 23.49, 25.83, and 25.65 ms.
The preceding D25/D26 run records 28.48, 24.63, 31.18, and 25.73 ms for the same sequence.
The mean changes from 27.50 ms to 25.14 ms in those single-context runs.
Browser startup remains about 7 seconds. The measured Wasm memory capacity remains 676,986,880 bytes.
The browser comparison is a small regression measurement. It does not establish a stable throughput ratio.

Three later CPU sampling runs cover 12 answer callbacks.
The previous D25/D26 sample contains about 324 ms of active sampled execution. The new sample contains about 305 ms.
Type-classified work changes from about 89 ms to 54 ms across these samples.
Sampled allocation/deallocation changes from about 61 ms to 49 ms.
Sampled copying/destruction changes from about 58 ms to 42 ms.
The categories are separate views and can overlap. Do not add those figures.
Compiler inlining and short profiles limit exact attribution.
The sampling evidence supports reduced type and memory work. It is not an allocation count or an isolated function timer.

Expression/statement evaluation and call machinery now form the largest broad remaining owner category.
Type work, ordinary matching, comparisons, name lookup, and scope collection remain visible.
This increment does not select a new type representation or another cache architecture.

## Final verification

All 551 native tests pass with all features enabled.
The terminal Wasm suite passes 2,353 checks. The IDE Wasm suite passes 1,633 checks.
Both include the four new valid pinned-JVM wrapper cases through their shared test module.
Formatting and Clippy pass with the three existing lint categories allowed. No source lint allowance is added.

The actual SpaceTime browser check passes seven checks, including trace selection, Go live, Pause/Run, and close.
All seven native replies match the pinned JVM event records in all six timing processes.
All five actual browser event replies match those records.
The established comparison normalizes only unordered payload fields.
Handler IDs, other list order, text, and patch positions remain significant.

The terminal, IDE, Counter, plain QL, and SpaceTime packages contain identical rebuilt Wasm bytes.
The final file contains 6,314,401 bytes.
The reference submodule sources and revisions remain unchanged.

## Evidence and reproduction

- [Native baseline](../experiments/runtime-performance/d27/baseline/native-jvm-comparison.json).
- [Native final comparison](../experiments/runtime-performance/d27/final/native-jvm-comparison.json).
- [Browser timing](../experiments/runtime-performance/d27/browser/browser-results-timing.json).
- [Actual browser checks](../experiments/runtime-performance/d27/browser/standalone-results.json).
- [New CPU profile summary](../experiments/runtime-performance/d27/profiles/summary.json).
- [Verification commands and hashes](../experiments/runtime-performance/d27/verification.json).

Run timing commands without concurrent project tests, builds, or profilers:

```sh
python3 scripts/build-standalone.py --example spacetime-ql
python3 experiments/runtime-performance/compare.py --output experiments/runtime-performance/d27/recheck
PROFILE=0 PERF_OUTPUT=experiments/runtime-performance/d27/browser-recheck node experiments/runtime-performance/browser.cjs
python3 experiments/runtime-performance/d27/reference/run.py
```

The [checkpoint README](../experiments/runtime-performance/d27/README.md) describes the stored reports and limits.
