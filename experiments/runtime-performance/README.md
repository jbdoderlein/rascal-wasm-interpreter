# Runtime performance probes

See [the investigation](../../docs/PERFORMANCE.md) for results and source findings.
These probes do not modify production runtime behavior.

Prerequisites: prepare SpaceTime QL with `python3 scripts/build-standalone.py --example spacetime-ql`.
Prepare the JVM harness from `experiments/reference/README.md` for the JVM probe.
Use the installed BetterRascal Playwright package and `/usr/bin/chromium`.

Commands:

```sh
node experiments/runtime-performance/browser.cjs
PROFILE=0 node experiments/runtime-performance/browser.cjs
python3 experiments/runtime-performance/analyze.py
python3 experiments/runtime-performance/run.py
```

The first browser run records V8 CPU samples from dedicated workers.
The second run records timers and interrupt counts without CPU sampling.
Both use a fresh browser context and production release Wasm.
Request interception adds measurement code to the worker JavaScript.
The four browser actions toggle the first and third answers.

The native and JVM probes use the seven-request sequence from `experiments/spacetime-ql/events/requests.json`.
Only the first answer is common to that event sequence and the browser toggle sequence.
The JVM probe includes Response body serialization in callback timing.
These are single-machine diagnostic runs, not statistical performance benchmarks.

Artifacts:

- `browser-results.json`: sampled startup, callback timers, and network timings.
- `browser-results-timing.json`: timers, interrupt counts, and linear memory capacity without CPU sampling.
- `cpu-summary.json`: exclusive categories and selected inclusive call stacks.
- `profiles.json`: generated raw V8 profiles, ignored by Git.
- `native-results.json`: native factory and callback times, outputs, and interrupt counts.
- `jvm-results.json`: JVM setup and callback times.
- `environment.json`: revisions, source hashes, commands, and tool versions.

The browser harness also checks that no page error or interpreter diagnostic occurs.
Full application correctness remains covered by the separate SpaceTime event comparison.

## D23 results

`baseline/` retains the pre-change measurements.
`d23/final/verification.json` records the verified implementation and final artifact.
`d23/final/native-jvm-comparison.json` contains the three-process comparison.
`d23/final/timing/` and `d23/final/sampled/` contain final browser measurements.

Repeat a comparison with:

```sh
python3 experiments/runtime-performance/compare.py --output experiments/runtime-performance/recheck
PERF_OUTPUT=experiments/runtime-performance/recheck/timing PROFILE=0 node experiments/runtime-performance/browser.cjs
```

`run.py --output <directory>` records one native/JVM pair.
`analyze.py --directory <directory>` summarizes that directory's raw CPU profile.
The prefix-only parser measurements are an intermediate stage. The final engine also hashes internal integer keys directly.

## Specialized profiling

[The native tools](tools/README.md) add Samply CPU sampling, Callgrind instruction counts, and Massif heap measurements.
[The findings](../../docs/PROFILING_TOOLS.md) identify module metadata copies and parser state-table growth.
