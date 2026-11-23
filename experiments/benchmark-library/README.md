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
| `realTime`, `getMilliTime` | Unix milliseconds from Rust SystemTime | Unix milliseconds from Date.now() |
| `getNanoTime` | Monotonic nanoseconds from Rust Instant, with an arbitrary process origin | Monotonic milliseconds from performance.now(), converted to nanoseconds |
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

The user approved two fixed browser clock imports on 2026-11-23.
`host.wall_time_ms() -> f64` supplies Date.now().
`host.monotonic_time_ms() -> f64` supplies performance.now().
Rust converts the monotonic milliseconds to integer nanoseconds by truncation.
The reported unit does not imply nanosecond precision.
Nonfinite or out-of-range clock values produce ClockError.
Both browser workers and the owned Wasm test hosts now supply these imports.
The runtime protocol is unchanged. The current Wasm artifact requires all five host imports.
Distribute the updated worker and Wasm artifact together.

## Executed checks

```sh
python3 experiments/benchmark-library/reference.py
cargo test --locked --release --test benchmark_library --test source_native --test module_tags_reference
cargo build --locked --release --example checker_probe
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/benchmark-library/wasm.cjs
node experiments/benchmark-library/browser.cjs
cargo build --locked --release --target wasm32-unknown-unknown --example parser_probe
node scripts/parser-wasm-smoke.cjs
cargo fmt --all -- --check
git diff --check
```

Ten reduced JVM observations pass and match native Linux results.
The reference runner checks the pinned revision and evaluator class location.
`cases.json`, `BenchmarkChecks.rsc`, and `reference-results.json` retain those inputs and observations.
The checks cover the wall-clock epoch scale, monotonic ordering, closure execution count, both benchmark overloads, and CPU helpers.
They do not compare nondeterministic duration values between runtimes.

The initial native checkpoint passed nine focused tests across the three targets.
The Benchmark target also checks errors from measured closures, unsupported JVM calls, and session recovery.
The initial native increment passed 30 selected Wasm checks before browser clocks were approved.
The browser clock increment passes 45 selected Benchmark Wasm checks and 25 parser Wasm checks.
The Benchmark checks cover live clocks, both source benchmark overloads, units with controlled clock values, invalid clock values, and recovery.
The latest native run passes the three Benchmark tests. The unchanged JVM observations were reused.
The actual browser/runtime-worker.js passes 11 focused checks in each of Chromium and Firefox.
These checks cover Unix time, elapsed time across requests, source helpers, and recovery after unsupported CPU timing.
`browser-results.json` records the browser counts. `wasm-results.json` records the latest Benchmark Wasm count.
No full suite, application gallery, deployment, or checker inventory rerun was required for the clock increment.

One bounded preparation probe used the original checker workspace with 60 million interruption polls and a 2 GiB address-space limit.
It completed in about 11.1 seconds with 47,835,899 polls.
`checker-preparation.json` records the next blocker: `util::Monitor::jobStart`, at Monitor.rsc line 43.
This probe did not execute checker initializers or check a module.
The original checker workspace and source pins remain unchanged.
