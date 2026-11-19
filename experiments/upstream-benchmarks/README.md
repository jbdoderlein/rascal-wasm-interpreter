# Upstream benchmark comparison

This experiment compares selected pinned Rascal workloads on native release Rust, production Wasm, and the JVM reference.
See [source preparation](README-sources.md) and [the source catalog](catalog.json) for exact edits, exclusions, and licenses.

The timed suite contains 15 cases:

- Factorial, Fibonacci, recursive reverse, and tree traversal use original upstream function bodies.
- Two tree cases combine original rewrite functions with deterministic result checks.
- Sorting and graph paths are separate standard-library supplements. They are not imported benchmark kernels.

Two additional cases report coverage. They do not contribute timing ratios.
The full factorial overload module requires the unsupported `datetime` declaration.
Recursive reverse at the original size of 100 exceeds our call-depth guard.
The pinned JVM passes both cases.
The original BubbleSort leaves descending input unchanged on the pinned JVM.
It remains a reference observation, not a sorting performance case.

## Run

Build the pinned JVM reference and its existing harness classpath first.
See [the reference harness](../reference/README.md).
Install the Rust Wasm target and Node.js.
Run from the repository root:

```sh
sh scripts/build-repl.sh --features browser-salix
python3 experiments/upstream-benchmarks/run.py --output experiments/upstream-benchmarks/results/recheck
```

The runner checks generated source bytes and builds the native release probe and Java probe.
It uses the production Wasm file from `web/`. Rebuild this file after runtime changes.
Each output directory contains the exact executed source manifest, raw observations, and a summary.
Use a new output directory to preserve earlier measurements.
The native entry point is [benchmark_probe.rs](../../examples/benchmark_probe.rs).

## Measurement scope

Each backend runs in three fresh processes. Engine order rotates between runs.
The processes run sequentially on the same permitted CPU.
Each case creates a fresh interpreter session. Module loading and deterministic input construction precede timing.
Each case runs one correctness call, three warmup calls, and five measured calls.
The report gives the median of 15 samples, divided by the common repetition count.
Each timed wrapper checks its result through Rascal equality and returns `true`.
Thus, unordered collection display order does not affect correctness.
All engines execute identical prepared modules, input values, wrappers, and batch counts.
The kernel bodies remain interpreted Rascal.

Times include command evaluation, parsing of one small batch command, and scalar result construction.
The Wasm host also serializes workspace input through the browser runtime protocol.
The native probe passes workspace records directly. This host cost differs between backends.
Wasm executes under Node/V8. These measurements are not browser measurements.
The JVM uses a 2 GiB heap limit. The experiment does not force garbage collection.
Short workloads and JVM compilation can produce substantial variation.
These results do not establish steady-state JVM throughput or complete language performance.
Inspect the minimum and maximum samples before interpreting small differences.

## Native library changes

The baseline default sort uses insertion sort.
The updated default sort uses a stable merge sort and retains a linear check for already ordered input.
It uses the existing Rascal comparison operation and interruption checks.
The supported types and error behavior remain unchanged.
The separate user-comparator sorting path remains unchanged.
The upstream sorting benchmark is not replaced by this implementation.

See [the measured report](../../docs/UPSTREAM_BENCHMARKS.md) for results and remaining costs.
