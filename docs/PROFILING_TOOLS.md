# Rust and Wasm profiling tools

Measured: 2026-11-18.
Status: tools tested. D24 implements the shared-metadata follow-up. Other runtime changes remain proposals.

## Tools selected

| Tool | Measurement | Result in this workspace |
| --- | --- | --- |
| Samply 0.13.1 with Firefox Profiler | Native CPU samples, Rust symbols, and source locations | Working with an optimized profiling build |
| Valgrind Callgrind 3.25.1 | Machine instruction counts and call relationships | Working; recording limited to the first answer |
| Valgrind Massif 3.25.1 | Useful live native heap and allocation stacks | Working through startup and seven Content requests |
| Chromium DevTools through CDP | Actual Wasm worker CPU samples | Working; existing D23 profiles were analyzed again |
| DHAT or heaptrack | Allocation frequency and lifetime | Useful follow-up tools. No new measurement from them is claimed here |

Samply was initially blocked by `kernel.perf_event_paranoid=2`.
The user installed Samply and changed that setting to 1.
The next recording attempt hit the locked-buffer limit.
Restricting the profiler process to one permitted CPU resolved this issue.
No additional kernel setting was necessary.
The workload is single-threaded. This affinity setting applies only to the profiling process and its child.

The native builds use release optimization, line information, and frame pointers.
They are separate from the production artifacts.
The profiling driver calls the existing Session API.
Its C helper sends Callgrind start/stop requests and reads the monotonic clock.
It records exact callback intervals so CPU samples can be assigned to the correct phase.

## Finding 1. Module metadata copies dominate the first answer

The earlier shared-value change removed the expensive recursive copies of runtime values.
Module metadata still uses owned maps, sets, types, and declaration structures.
`Evaluator.environment_for_scope` clones a module environment when execution changes module context.
Returning from the call then destroys that copied environment.

Samply recorded 180 samples inside the selected first-answer interval:

| Non-overlapping operation | Samples | Share |
| --- | ---: | ---: |
| `ModuleEnvironment.clone` | 55 | 30.6% |
| Destroy `ModuleEnvironment` | 31 | 17.2% |
| Combined | 86 | 47.8% |

This is a short interval. The percentages are approximate.
Callgrind independently recorded 700,799,936 instructions for that answer:

| Operation | Instructions | Share |
| --- | ---: | ---: |
| Clone module metadata | 220,981,807 | 31.5% |
| Destroy copied metadata | 161,331,304 | 23.0% |

Instruction shares are not CPU-time shares.
Both tools identify the same source of unnecessary work.
The earlier actual Wasm event profile also assigns about 38% of active sampled time to creating and destroying module environments.
That Wasm sequence contains four answer changes, rather than only the first answer.
Its `environment_for_scope` samples overlap the clone samples. Do not add them again.

Source: `src/session/modules.rs`, `ModuleEnvironment` and `environment_for_scope`.
Call boundaries are in `src/session/functions.rs`, `call_alternative`.

Proposed next change: share module metadata snapshots and copy only the metadata changed by declarations or reloads.
Preserve captured module environments, private type visibility, transactional reloads, and REPL changes.
This is the highest-priority next callback optimization.
The measured fraction is not a promised speedup.

## Finding 2. Parser state tables dominate peak heap

Massif measured a useful live native heap peak of 960,406,367 bytes, about 916 MiB.
Allocator overhead at that point adds about 5.5 MiB.
The largest resize-allocation branch accounts for 882,523,528 bytes, or 91.9% of the useful heap.
The stacks identify parser state tables:

- About 684 MiB under `Parser.schedule`.
- About 158 MiB under `Parser.wait`.
- The allocations come through `RawTable.reserve_rehash` during full module parsing.

Old and new buffers coexist while a table grows.
This creates a large temporary peak. It does not establish a memory leak.
The native measurement uses 64-bit pointers and the native allocator.
The earlier browser measurement records Wasm linear memory capacity.
These measurements describe different storage and must remain separate.

Proposed work: reduce retained state size and duplication, then reduce table-growth peaks.
Changing initial capacities alone can move or increase memory costs.
Measure the actual grammar workloads before selecting that change.
Parser forest identity, late continuations, ambiguity, and interruption must remain correct.

## Finding 3. Header parsing still processes ignored bodies

In the marked native startup interval, full module parsing accounts for about 75% of samples.
Module-header reading accounts for about 23%.
The header grammar consumes the body through `ModuleRemainder`, although only the declared name is needed.
The header cache avoids repeated scans. Each newly loaded source still incurs this first scan.

Proposed work: read the complete header through a prefix entry point in the same parser engine.
Preserve tags, comments, qualified names, invalid-header rejection, and source locations.
Do not select module names through a regular-expression approximation.

## Scope and verification

All seven replies from each final profiled process match the pinned JVM replies.
The comparison normalizes only the existing selected map/set payload fields.
The production source hashes still match the verified D23 build.
The production Wasm remains SHA-256
`5a97a0ea4279fd2cb26792f788c39a371059a9f17d2648aef46ec92adaacec8f`.
No new interpreter behavior or production artifact was installed by this investigation.

Callgrind logged a Valgrind `brk segment overflow` warning and continued.
All seven replies still matched the JVM. Samply independently confirmed the metadata cost.

Callgrind and Massif change execution cost substantially.
Do not compare their elapsed times with native or JVM benchmark times.
Samply sampling also adds overhead. The earlier benchmark report remains the latency baseline.
Optimized Rust inlining can make inclusive attribution surprising.
Recursive inclusive call rows can exceed 100%. Do not sum those rows or add parent and child costs.
The findings above use selected non-overlapping paths and cross-check different tools.

Records are under `experiments/runtime-performance/tools/`:

- `samply-phases-summary.json`: CPU samples, split by monotonic phase intervals.
- `native-summary.json`: instruction counts and peak heap allocation branches.
- `wasm-metadata-summary.json`: metadata paths in the actual Wasm profile.
- `verification.json`: build identity and selected semantic checks.
- Per-tool environment files: exact commands, tool versions, and source hashes.

## Reproduce and inspect

The example sources and resources must already be prepared.
Use Linux, Rust, `cc`, `ar`, Valgrind development headers, Samply, and `taskset`.

```sh
python3 experiments/runtime-performance/tools/run.py --tool samply
python3 experiments/runtime-performance/tools/analyze-samply.py
python3 experiments/runtime-performance/tools/run.py --tool callgrind
python3 experiments/runtime-performance/tools/run.py --tool massif
python3 experiments/runtime-performance/tools/summarize.py
```

Open the native CPU profile with:

```sh
samply load experiments/runtime-performance/tools/native-phases.json.gz
```

This opens Firefox Profiler through Samply's local symbol server.
Keep the `.syms.json` sidecar beside the profile.
Raw profiler output is generated local data. The scripts reproduce it.
The compact reports remain ordinary repository files.

## Tool references

- [The Rust Performance Book: profiling](https://nnethercote.github.io/perf-book/profiling.html).
- [Samply usage and Linux requirements](https://github.com/mstange/samply).
- [Callgrind manual](https://valgrind.org/docs/manual/cl-manual.html).
- [Massif manual](https://valgrind.org/docs/manual/ms-manual.html).
- [DHAT manual](https://valgrind.org/docs/manual/dh-manual.html).
- [Chrome Wasm DWARF debugging](https://developer.chrome.com/docs/devtools/wasm).

The Chrome DWARF guide documents C/C++ setup.
It is not evidence that Rust type inspection works in this workspace.
The verified Wasm method here is worker CPU sampling with Rust function names.
Code-size tools such as Twiggy answer a different question: which compiled code retains binary size.
They do not measure execution time or live interpreter heap.

## D24 follow-up

The user approved shared module metadata after these initial profiles.
[D24](MODULE_METADATA.md) implements this change and records the new latency and profile checks.
The initial owned-metadata findings above describe the earlier runtime.
The new Callgrind first-answer interval contains 309 million instructions.
Metadata copies and destruction no longer dominate that interval.

To retain a separate profile run:

```sh
python3 experiments/runtime-performance/tools/run.py --tool samply --output experiments/runtime-performance/d24/profiling
python3 experiments/runtime-performance/tools/analyze-samply.py --input experiments/runtime-performance/d24/profiling
python3 experiments/runtime-performance/tools/run.py --tool callgrind --output experiments/runtime-performance/d24/profiling
```

## Salix phase follow-up

The [callback phase experiment](SALIX_CALLBACK_PHASES.md) measures the Rascal-level work inside the actual Wasm callback.
It uses a separate instrumented build. Production sources and artifacts remain unchanged.
Model updates, view construction, and diff calculation account for about 91 percent of the selected callback time.
Repeated concrete syntax pattern preparation accounts for about 18 ms inside the model update in the deeper pass.
See the report for timing overhead, nested measurements, and correctness checks.

## Interpreter work outside concrete preparation

The [interpreter-level follow-up](INTERPRETER_COSTS.md) analyzes three new production Wasm CPU profiles.
It excludes concrete pattern/template preparation stacks before it groups the remaining interpreter work.
Name/import lookup and runtime type work are the largest recognized remaining owners.
Allocation and copying form a separate leaf-level view of the same samples.
The report identifies repeated fixed built-in schema construction during lookup as a specific follow-up candidate.
No runtime change is included in that measurement.
