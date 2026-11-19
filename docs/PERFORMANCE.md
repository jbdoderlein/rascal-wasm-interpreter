# Runtime performance investigation

Measured: 2026-11-18.
Target: the prepared standalone SpaceTime QL application.
Status: the investigation established the baseline below. D23 now confirms implementation of the proposed changes.

## D23 implementation result

Status: implemented and verified on 2026-11-18.
The final changes are parsed-module reuse, shared immutable payloads, interned parser prefixes, and integer-state hashing.
See [shared storage](SHARED_VALUES.md), [module caching](tasks/MODULE_PARSE_CACHE.md), and [parser continuations](tasks/PARSER_CONTINUATION_PERFORMANCE.md).

| Measurement | Before D23 | Final D23 |
| --- | ---: | ---: |
| Browser startup, fresh context | 62.98 s | 7.25 s |
| Dependency preparation, five passes | 45.25 s | 6.57 s |
| Final module loading and evaluation | 16.08 s | 0.126 s |
| First browser answer callback | 1.41 s | 0.094 s |
| Fourth browser answer callback | 3.77 s | 0.106 s |
| Peak Wasm linear memory capacity in the four-toggle flow | 1,118 MiB | 646 MiB |

Three fresh-process comparisons produced these first-answer times:

| Runtime | Run 1 | Run 2 | Run 3 | Median |
| --- | ---: | ---: | ---: | ---: |
| Native release Rust | 85.9 ms | 84.7 ms | 85.8 ms | 85.8 ms |
| Pinned JVM | 57.8 ms | 82.4 ms | 83.6 ms | 82.4 ms |

The requested native performance range is achieved for this selected first answer.
The native median is close to the JVM median. It does not establish a general speed advantage.
Both measurements include response JSON serialization.
The native process runs before the JVM process in each batch. No other project benchmark runs concurrently.
These three samples are diagnostic measurements, not a statistical language benchmark.

The final browser worker handles the four answer callbacks in 94.0, 93.3, 114.4, and 106.4 ms.
The original client applies the replies and updates the graph.
Seven native replies and five actual browser event replies still match the pinned JVM.
The final startup sample assigns about 34% of exclusive time to hashing and hash-table work, down from about 67% in the baseline profile.

All 540 native tests pass with all features enabled.
The final terminal and BetterRascal Wasm suites pass 2,345 and 1,625 checks.
Each final debug-native, release-native, and Wasm stack suite passes 250 observations.
Counter, plain QL, BetterRascal preview, and the selected actual SpaceTime browser flow pass.
Formatting passes. Clippy passes with the three previously documented lint categories allowed.
No source lint allowances or new dependencies were added.

The final artifact has 6,303,706 bytes and SHA-256
`5a97a0ea4279fd2cb26792f788c39a371059a9f17d2648aef46ec92adaacec8f`.
Web, BetterRascal, Counter, plain QL, and SpaceTime packages contain this same artifact.
Reload an existing application page to create a worker with the new runtime.

[The verification record](../experiments/runtime-performance/d23/final/verification.json) contains commands, source hashes, artifacts, and result links.
The `baseline/` directory retains the initial measurements.
The first D23 stage is recorded under `d23/`. Its native first-answer median was 87.3 ms and browser startup was 13.1 seconds.
The final stage under `d23/final/` adds integer-state hashing.

See [the specialized profiling report](PROFILING_TOOLS.md) for the next measured bottlenecks.

### Remaining costs

First-time module parsing still accounts for most startup time.
The cache avoids repeated parsing. It does not eliminate the first parse.
Peak linear memory capacity remains high at about 646 MiB in this flow.
Map and set lookup still use linear searches.
Scalar strings and module type metadata retain their existing representations.
These are remaining optimization candidates. The current data does not establish their cost in larger applications.
The selected event sequence does not establish performance for all Salix or Rascal programs.

## Baseline startup before D23

Two fresh Chromium contexts completed startup in 63.0 and 74.8 seconds.
The first run in the table uses exchange timers without CPU sampling.
The second run adds V8 CPU sampling in the interpreter worker.
Both use the production release Wasm artifact.
The measurement code changes JavaScript through test request interception.
The timer-only run also counts cooperative interrupt checks.

| Stage | Without CPU sampling | With CPU sampling |
| --- | ---: | ---: |
| Wasm download and instantiation | 0.029 s | 0.031 s |
| Five dependency preparation passes | 45.25 s | 52.36 s |
| Final workspace evaluation | 16.08 s | 20.60 s |
| Boot Content callback | 0.88 s | 1.00 s |
| Initialization Content callback | 0.44 s | 0.49 s |
| Total page startup | 62.98 s | 74.79 s |

These are diagnostic runs on one machine. They are not a statistical browser or language benchmark.
The local HTTP request durations sum to approximately 0.15 seconds in each run.
That sum is not a critical-path measurement because requests can overlap.
The 404 source-root probes do not explain the long startup.

### Repeated parsing

`ProjectModules.evaluate` calls `module_prepare` after each batch of missing dependencies.
The five calls supply 1, 2, 11, 22, and 25 external modules.
`Session.prepare_modules` parses the reachable source graph again on each call.
It also reads module headers again. The final `repl_evaluate` prepares and parses that graph again.
There is no parsed-module cache.
Eight further source modules come from the embedded standard library.
The complete source group has 33 modules and 177,038 UTF-8 source bytes.

The sampled startup spends about 70.9 of 74.7 seconds inside the parser entry path.
About 67% of total sampled time is self time in hashing and hash-table functions.
The parser stores continuation items in hash sets.
Each `Item` contains a vector of child node IDs. Scheduling and continuation storage clone and hash these items.
The optimized shared-prefix graph is not implemented.
The module-header grammar also consumes the ignored body through `ModuleRemainder`.
Repeated header reads therefore process the body again.

Sources: `browser/module-loader.js`, `src/session/modules.rs`, `src/command.rs`, and `src/parser.rs`.
See `experiments/runtime-performance/cpu-summary.json` for exclusive and inclusive samples.
Do not add inclusive percentages from parent and child functions.

## Baseline event execution before D23

The browser test toggles the first answer on and off, then the third answer on and off.
The trace grows during this sequence.

| Operation | Worker callback, without CPU sampling | Browser action through two animation frames |
| --- | ---: | ---: |
| First answer on | 1.41 s | 1.57 s |
| First answer off | 2.01 s | 2.13 s |
| Third answer on | 3.09 s | 3.18 s |
| Third answer off | 3.77 s | 3.87 s |

Most action time is inside the worker callback.
The iframe transport and browser drawing do not explain these delays.

In the sampled event run, exclusive time divides as follows:

| Work | Share of sampled event time |
| --- | ---: |
| Cloning values and other data | 38.0% |
| Allocator functions | 32.5% |
| Destruction and deallocation | 23.1% |
| Idle | 4.2% |
| Other work | 2.3% |

Thus, about 94% of sampled event time goes to copying, allocation, and destruction.
The largest observed caller of `Value.clone` is variable lookup through `resolve_name`.
Assignments, argument preparation, function calls, and field access also copy values.
Module-environment copying was an initial candidate. It is not the main cost in this event profile.
The tracing collector and interrupt checks are also not the main sampled event cost.

`Value` uses owned `String`, `Vec`, and `BTreeMap` fields with derived `Clone`.
Reading a variable copies its nested value. Passing arguments can copy it again.
SpaceTime values contain traces, states, syntax trees, and models.
These copies become more expensive as the trace grows.
Map and set lookup also use linear searches in the current representation.
That is a separate scalability issue. It is not the dominant sampled cost in this short sequence.

The Wasm linear memory reaches about 821 MiB during startup and 1,118 MiB after the four events.
These numbers measure linear memory capacity. They do not measure live Rust objects or establish a memory leak.
Wasm memory does not shrink when the allocator frees an object.

Sources: `src/value.rs`, `Evaluator.binding_value` in `src/session/modules.rs`,
`src/session/functions.rs`, and `src/session/matching.rs`.

## Baseline Rust and JVM comparison

The native release Rust probe also takes seconds for callbacks.
This establishes that the problem exists outside Wasm.

| First answer callback | Measured time |
| --- | ---: |
| Browser Wasm, without CPU sampling | 1.41 s |
| Native release Rust | 1.67 s |
| Pinned JVM | 0.089 s |

The native session, imports, and factory take about 14.8 seconds before the callbacks.
The JVM session, imports, and factory take about 5.2 seconds.
The browser startup also includes the repeated preparation passes described above.
Do not treat these startup totals as identical loading pipelines.
The pinned JVM executes the selected first answer in approximately 0.1 seconds.
That JVM measurement includes conversion of the Response body to JSON text.
The first answer payload is the same as the browser and native first-answer payload.
Later JVM comparison requests use trace selection and controls, not the browser's four-toggle sequence.
Do not compare those later rows as identical operations.

The Rust compiler optimizes the interpreter implementation.
It does not compile the Rascal module to native code.
Rascal still executes through the AST evaluator.
The current parser repeats work, and value reads perform recursive copies.
A compiled implementation language cannot remove those required copies automatically.
The JVM reference returns existing value objects from variable lookup.
See `Expression.QualifiedName.interpret` in the pinned Rascal source.

## Confirmed implementation sequence

1. Reuse parsed module headers and ASTs within a session.
   Validate the source URI and exact source text. Reuse preparation results during final loading.
   Preserve reload transactions, source diagnostics, and interruption.
   User grammars remain runtime data. New grammar modules must still load and execute dynamically.
2. Use shared immutable storage for runtime values.
   Make variable reads and argument passing share nested data.
   Copy only the changed container or path during updates.
   Preserve Rascal equality, retained closures, scope collection, and assignment semantics.
3. Reduce parser continuation hashing and prefix copying.
   Measure after repeated parsing is removed. Keep the shared parser requirement.
4. Measure map/set indexing and selected library operations after the main costs are removed.
   Direct Rust JSON parsing remains a possible library optimization.

The user confirmed this sequence under D23 on 2026-11-18.
No speedup factor is claimed before the changes are implemented and checked.

## Reproduce

Prepare the standalone package and pinned JVM harness first.

```sh
node experiments/runtime-performance/browser.cjs
PROFILE=0 node experiments/runtime-performance/browser.cjs
python3 experiments/runtime-performance/analyze.py
python3 experiments/runtime-performance/compare.py --output experiments/runtime-performance/d23/recheck
```

The browser harness uses BetterRascal's Playwright dependency and `/usr/bin/chromium`.
It starts its own local server. It does not use the user's existing browser profile.
`profiles.json` is generated output and is ignored by Git. The compact CPU summary remains available.
See the experiment README for artifacts and measurement scope.

## Upstream benchmark follow-up

The [upstream comparison](UPSTREAM_BENCHMARKS.md) adds repeatable native, Wasm, and JVM workloads.
It preserves original factorial, Fibonacci, reverse, and tree traversal function bodies.
Separate library supplements measure sorting and graph paths.
The first measured library change replaces default insertion sort with stable merge sort.
This change uses the existing native library interface. It does not replace upstream benchmark functions.

## Shared metadata follow-up

[D24](MODULE_METADATA.md) shares module metadata tables at function boundaries.
The selected native first-answer median falls from 85.2 ms to 36.8 ms.
The new JVM median is 75.7 ms. Native startup remains about 7 seconds.
The initial D23 results above remain historical measurements.

## Salix callback phases

The [phase measurements](SALIX_CALLBACK_PHASES.md) divide the actual Wasm callback into Rascal-level operations.
The selected callback spends about 23 ms on model update, 14 ms on view construction, and 14 ms on diff calculation.
The deeper pass attributes about 18 ms to concrete pattern preparation during QL updates.
Reusing prepared patterns for unchanged grammars and resolved types is a new optimization candidate.
This measurement does not implement a new cache or alter production behavior.
