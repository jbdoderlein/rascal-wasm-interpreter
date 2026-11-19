# Salix callback phases

This experiment measures Rascal and interpreter work inside a Wasm SpaceTime callback.
It does not measure DOM patching or browser paint.
It leaves production runtime files and Rascal source files unchanged.

The build script copies the Rust runtime into `build/runtime`.
It adds an experimental Wasm import that records phase entry and exit times.
It builds this copy into a separate target directory.
The browser harness substitutes that Wasm file through a request route.
It adds the matching host import only to the worker script served by the test route.
No production feature, API, or binding is added.

## Reproduce

Build the normal SpaceTime example first. Install BetterRascal's Playwright dependency and Chromium.
Run from the repository root:

```sh
python3 experiments/salix-phases/prepare.py --boundaries-only
PHASE_OUTPUT=experiments/salix-phases/results node experiments/salix-phases/browser.cjs
python3 experiments/salix-phases/analyze.py
python3 experiments/salix-phases/prepare.py
PHASE_OUTPUT=experiments/salix-phases/deep-results node experiments/salix-phases/browser.cjs
python3 experiments/salix-phases/analyze.py --directory experiments/salix-phases/deep-results
```

Use other output directories to preserve the recorded results.
The build script checks each instrumentation insertion point before it changes the copied source.
The boundary build was reproduced after the initial run. Its Wasm SHA-256 hash matched the initial build.
The normal production Wasm hash remained unchanged throughout the experiment.

## Measurement

Each pass uses three fresh browser contexts per build.
Each context changes the first checkbox twice, then the third checkbox twice.
The control and instrumented build order alternates between contexts.
The control runs use the normal production Wasm file with the same JavaScript exchange timer.
The instrumented runs add phase markers.
All event requests and normalized response patches must match their control run.
There are 12 control events and 12 instrumented events in each pass.

The clock is the worker's `performance.now()` clock.
Markers run synchronously when execution crosses a selected Rust or Rascal boundary.
The analyzer checks stack balance and that the disjoint phase durations sum to the complete exchange time.
An outer phase owns all nested work. Nested diagnostic times are subsets, not additional phase costs.
Recursive timings use the outermost occurrence of each marker ID.
Function entry counts include attempted overload alternatives. They are not counts of successful function bodies.

The first pass marks the main Salix phases with 178 marker events per callback.
The deeper pass adds QL evaluation, concrete pattern preparation, grammar restriction preparation, and diff helper markers.
It records 1,062 or 1,430 marker events per callback.
The markers add overhead. Scheduling, allocation, and engine warmup also cause variation.
Reported times are approximate phase estimates, not exact uninstrumented timings.
The summary retains ranges and control measurements.

Primary phase means add to the mean total. Separate phase medians need not add to the median total.
Nested diagnostic times must not be added to primary phase totals.
The second pass has more markers and therefore reports its diagnostic times separately.
No profiler or other project workload ran concurrently with the timing passes.

The [report](../../docs/SALIX_CALLBACK_PHASES.md) gives the findings.
