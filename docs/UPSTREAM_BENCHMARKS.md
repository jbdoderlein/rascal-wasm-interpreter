# Upstream benchmark comparison

Date: 2026-11-18.
Status: executed. All 15 timed cases pass on native release Rust, production Wasm, and the pinned JVM.
Two additional cases identify unsupported language or recursion requirements.

The suite imports original factorial, Fibonacci, recursive reverse, and tree traversal functions.
The extraction preserves each selected function body and its license notice.
It removes host timing, random input generation, and unrelated driver code.
The source catalog records exact edits, source hashes, and exclusions.
Sorting and graph paths are separate library supplements. They are not upstream benchmark kernels.

## Default-sort improvement

The native default sort used insertion sort. Descending input required quadratic comparison work.
The new implementation uses stable merge sort. A preliminary check retains linear work for already ordered input.
Comparison errors, interruption, supported types, and input immutability retain their existing behavior.
The separate user-comparator sorting path remains unchanged.
This change uses the existing List/Set native interface. It introduces no new binding mechanism.

All times below are milliseconds per wrapper operation. Lower values are better.
Each reported median contains 15 samples from three fresh processes.
The wrappers include result checks. Module loading and input construction precede timing.

| Input | Native before | Native after | Wasm before | Wasm after |
| --- | ---: | ---: | ---: | ---: |
| sort-descending-1000 | 14.58 | 2.34 | 19.10 | 2.18 |
| sort-descending-4000 | 187.55 | 3.08 | 272.56 | 3.24 |
| sort-ordered-4000 | 2.66 | 2.43 | 2.30 | 2.24 |
| sort-duplicates-4000 | 93.37 | 3.53 | 132.40 | 3.79 |

The 4,000-element descending case improves by 60.8 times in native Rust and 84.1 times in Wasm.
The duplicate case improves by 26.4 times and 35.0 times, respectively.
These factors describe these complete wrapper operations. They do not describe application startup or general Rascal execution.

## Comparison after the change

| Workload | Category | Native ms | Wasm ms | JVM ms |
| --- | --- | ---: | ---: | ---: |
| factorial-20 | upstream-kernel | 0.0367 | 0.0433 | 0.0536 |
| fibonacci-15 | upstream-kernel | 3.6158 | 8.9608 | 3.8822 |
| fibonacci-20 | upstream-kernel | 40.3426 | 98.3747 | 25.5871 |
| reverse-32 | upstream-kernel | 0.1765 | 0.2080 | 0.4687 |
| reverse-48 | upstream-kernel | 0.2849 | 0.3276 | 0.3312 |
| visit-count-127-nodes | upstream-kernel | 0.6062 | 0.9091 | 0.4943 |
| visit-rewrite-and-count-511-nodes | upstream-combination | 8.4276 | 10.5925 | 5.0677 |
| visit-two-swaps-511-nodes | upstream-combination | 13.8076 | 15.1335 | 5.5616 |
| sort-descending-1000 | stdlib-supplement | 2.3416 | 2.1842 | 78.7829 |
| sort-descending-4000 | stdlib-supplement | 3.0824 | 3.2398 | 120.1358 |
| sort-ordered-4000 | stdlib-supplement | 2.4310 | 2.2362 | 120.6282 |
| sort-duplicates-4000 | stdlib-supplement | 3.5340 | 3.7856 | 110.6641 |
| shortest-chain-100 | stdlib-supplement | 2.3668 | 2.0505 | 0.6570 |
| shortest-chain-500 | stdlib-supplement | 3.7334 | 7.6148 | 1.9168 |
| shortest-chain-2000 | stdlib-supplement | 26.3886 | 44.4869 | 5.5906 |

Native Rust is competitive on small factorial and recursive reverse in this measurement.
The JVM remains faster on Fibonacci 20, tree rewrites, and larger graph paths.
The kernels remain interpreted Rascal on each runtime.
Rust and Wasm do not remove interpreter dispatch, allocation, or language-level algorithm costs.

The tree rewrite case includes rewriting and counting.
The swap case includes two complete swaps and equality against the original asymmetric tree.
The counting case uses 127 nodes. The rewrite and swap cases use 511 nodes.
Sorting cases use 1,000 or 4,000 values. Graph cases use chains with the specified edge count.

The short factorial and reverse measurements vary between runs, especially on the JVM.
Three warmups do not establish steady-state JVM throughput.
Small changes in unrelated cases do not establish an effect from the sort change.
The Wasm measurements use Node/V8, not a browser.
Host request preparation differs between direct native evaluation and the Wasm JSON protocol.
See the [measurement scope](../experiments/upstream-benchmarks/README.md#measurement-scope) before interpreting ratios.

## Coverage and reference observations

- Full factorial overload module: native and Wasm report `UnsupportedSyntax` at the `datetime` declaration. The JVM passes.
- Reverse with 100 elements: native and Wasm report `ResourceLimit` at the call-depth guard. The JVM passes.
- Original BubbleSort: the pinned JVM returns unchanged descending elements. This benchmark is unsuitable for sorting throughput comparisons.
- Memoized Fibonacci and other excluded sources remain separate catalog entries. The harness does not remove annotations to manufacture support.

The extracted factorial integer kernel does not establish support for all 21 original overloads.
The two unsupported cases remain outside performance ratios.

## Next measured targets

Most basic library operations already execute in Rust.
Adding more bindings alone will not resolve the measured application costs.
The [Samply and Callgrind profiles](PROFILING_TOOLS.md) identify module metadata cloning and destruction as major callback costs.
At the time of this benchmark, sharing module metadata remained a proposal.
The later [D24 follow-up](MODULE_METADATA.md) implements that change and measures SpaceTime callbacks.
The benchmark results above describe the earlier runtime.

The existing native graph primitive still searches a vector to identify nodes.
Its large-chain result is slower than the JVM result. Node indexing is the next library candidate.
A general value index requires a correct Rascal equality and hashing contract.
Do not use value display text or allocation addresses as keys.
Tree rewrite and recursive-call costs also need separate profiles before selecting changes.
See the [native library audit](tasks/NATIVE_ACCELERATION_CANDIDATES.md) for source references and constraints.

## Evidence and reproduction

- [Harness and commands](../experiments/upstream-benchmarks/README.md).
- [Source catalog](../experiments/upstream-benchmarks/catalog.json) and [source preparation](../experiments/upstream-benchmarks/README-sources.md).
- [Baseline summary](../experiments/upstream-benchmarks/results/baseline/summary.json).
- [Merge-sort summary](../experiments/upstream-benchmarks/results/merge-sort/summary.json).
- [Verification record](../experiments/upstream-benchmarks/results/verification.json).

The summaries retain raw sample ranges, exact executed modules, runtime hashes, and the pinned reference revision.
The final summary records the CPU model, selected CPU, compiler, Node, Java, and operating system.
Raw observations reside beside each summary.
The baseline predates environment-field recording. Both runs used the same machine and installed tool versions.
Reference submodule sources remain unchanged.

## Runtime verification

All 542 native tests pass with all features enabled.
The production terminal Wasm suite passes 2,345 checks. The IDE Wasm suite passes 1,625 checks.
Formatting and Clippy pass with the three previously recorded lint categories allowed.
New tests cover large descending input, ordered input, duplicates, large integers, Unicode, input immutability, and interruption recovery.
The source preparation check confirms all five fixture modules against the pinned source bytes.

The Counter, plain QL, SpaceTime, terminal, and IDE packages contain identical rebuilt Wasm bytes.
The actual Chromium check passes SpaceTime startup, four answer changes, and close without reported errors.
Startup takes 7.05 seconds in this check. This is a regression check, not evidence of a startup gain from sorting.
The production Wasm file contains 6,305,071 bytes.
See the verification record for its SHA-256 hash and exact check commands.
