# Headless Monitor bindings

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Reference behavior

The checker imports `util::Monitor` at Checker.rsc line 63.
Its job operations report progress while it processes module components.
`library/util/Monitor.java` delegates these operations to IRascalMonitor.
`debug/NullRascalMonitor.java` defines the headless behavior used by our JVM comparison runner.
It discards start, step, todo, and warning events. It returns zero from jobEnd, including unknown jobs.
It keeps no job state or output.

The native registry now implements this headless behavior for the unchanged bundled source.
It validates positional signatures, keyword names, and keyword types.
The Rascal implementations of job, voidJob, loopJob, and loopVoidJob remain ordinary source functions.
No upstream snapshot or source pin changed.
No monitor event protocol, progress UI, host import, or global state was added.

The Java jobIsCancelled method returns a Boolean, but the pinned Rascal declaration returns void.
The reduced JVM observation confirms that the Rascal call produces no value.
Our binding retains that observed void result. It does not expose a new cancellation Boolean.
The existing cooperative interruption checks still abort execution and preserve completed writes.

## Executed checks

```sh
python3 experiments/monitor-library/reference.py
cargo test --locked --release --test monitor_library --test source_native --test benchmark_library
cargo build --locked --release --example checker_probe
cargo fmt --all -- --check
git diff --check
```

All 19 reduced JVM observations pass and match native Rust.
The reference runner checks the pinned revision and the loaded evaluator class location.
The fixture checks all six native operations, defaults, explicit keywords, unknown job labels, and silent warning output.
It also checks value and void blocks, all three stepper forms, list/set loop helpers, and exception propagation.
Set-loop results use semantic set equality, not iteration order.

Ten distinct focused native tests pass across the three targets.
The Monitor target includes interruption inside a prepared job, preserved writes, recovery, and reset.
The first interruption test attempted to parse the entire loop inside its budget.
That budget expired before any writes. The final test prepares the function first, then interrupts its execution.
After that test correction, the Monitor and source-native targets pass together.
The Benchmark target passed in the preceding run and was not repeated.

This increment uses target-independent fixed bindings and adds no browser interface.
No Wasm, browser, full suite, gallery, or complete checker inventory ran.
Wasm execution of these new bindings remains unverified until the next feature checkpoint.

## Checker preparation

One bounded probe prepared the original checker workspace with a limit of 60 million interruption polls and 2 GiB address space.
It completed after 53,267,411 polls in about 11.3 seconds.
`checker-preparation.json` records the next blocker:
`util::Reflective::getLineSeparator`, at Reflective.rsc line 30.
No static module source was missing.
This result establishes preparation progress. It does not establish module initialization or checker execution.
