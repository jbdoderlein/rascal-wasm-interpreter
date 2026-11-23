# Benchmark library support

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Why the checker imports Benchmark

`compiler/lang/rascalcore/check/Checker.rsc` imports `util::Benchmark` at line 64.
It calls `cpuTime()` before checking at line 492 and computes a duration at line 517.
The checker prints that duration when verbose output is enabled.
The clock calls themselves are unconditional on that path.
`check/Import.rsc` also imports Benchmark and records a CPU timestamp at line 440.
Neither file calls `heapDump`.

The loader prepares all declarations in an imported source module.
The first unregistered declaration in Benchmark was `heapDump`, so preparation stopped before any clock call.
This diagnostic did not indicate that the checker needed a JVM heap dump.

## Implemented scope

The fixed native registry now recognizes every native declaration in the unchanged Benchmark source.
Signature and keyword checks still apply.
The source functions `benchmark` and the timing helpers execute as ordinary Rascal code.
The loader now accepts the inert `@example` tag that occurs in this source.
No upstream snapshot or provenance manifest changed.

| Operation | Native runtime | Wasm runtime |
| --- | --- | --- |
| `realTime`, `getMilliTime` | Unix milliseconds from Rust SystemTime | Explicit unsupported error |
| `getNanoTime` | Monotonic nanoseconds from Rust Instant, with an arbitrary process origin | Explicit unsupported error |
| `cpuTime`, `userTime`, `systemTime` | Linux current-thread resource usage, converted to nanoseconds | Explicit unsupported error |
| JVM heap statistics, `heapDump`, `gc` | Explicit unsupported error | Explicit unsupported error |

Other native operating systems do not yet provide the thread CPU clocks.
Linux uses `getrusage(RUSAGE_THREAD)` through libc. CPU time includes user and system time.
The values have nanosecond units. The measurement resolution can be coarser.
See the reference `library/util/Benchmark.java` and `interpreter/utils/Timing.java` for the corresponding JVM operations.
Native elapsed time includes synchronous execution of the measured Rascal closure.
CPU clocks do not substitute elapsed wall time for CPU time.
JVM heap statistics do not substitute Wasm linear-memory capacity or process RSS for heap values.
Unsupported calls do not prevent import or discard session bindings.

Two fixed browser clock imports are proposed for Unix milliseconds and monotonic elapsed time.
The implementation awaits user confirmation before changing the host ABI.
No browser host or protocol changed in this increment.

## Executed checks

```sh
python3 experiments/benchmark-library/reference.py
cargo test --locked --release --test benchmark_library --test source_native --test module_tags_reference
cargo build --locked --release --example checker_probe
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/benchmark-library/wasm.cjs
cargo fmt --all -- --check
git diff --check
```

Ten reduced JVM observations pass and match native Linux results.
The reference runner checks the pinned revision and evaluator class location.
`cases.json`, `BenchmarkChecks.rsc`, and `reference-results.json` retain those inputs and observations.
The checks cover the wall-clock epoch scale, monotonic ordering, closure execution count, both benchmark overloads, and CPU helpers.
They do not compare nondeterministic duration values between runtimes.

Nine focused native tests pass across the three targets.
The Benchmark target also checks errors from measured closures, unsupported JVM calls, and session recovery.
Thirty selected Wasm checks pass. They cover import, explicit unsupported services, and recovery.
No full suite or browser run was required for this increment.

One bounded preparation probe used the original checker workspace with 60 million interruption polls and a 2 GiB address-space limit.
It completed in about 11.1 seconds with 47,835,899 polls.
`checker-preparation.json` records the next blocker: `util::Monitor::jobStart`, at Monitor.rsc line 43.
This probe did not execute checker initializers or check a module.
The original checker workspace and source pins remain unchanged.
