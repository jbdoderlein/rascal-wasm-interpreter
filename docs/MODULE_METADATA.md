# Shared module metadata

Date: 2026-11-18.
Decision: [D24](DECISIONS.md#d24-shared-module-metadata), confirmed by the user.

## Implementation

Module calls previously cloned owned metadata maps and declaration structures.
The first-answer profiles attributed much of the callback work to these copies and their destruction.
See [the initial profiles](PROFILING_TOOLS.md#finding-1-module-metadata-copies-dominate-the-first-answer).

The session and its module environments now share these payloads through the existing `Shared<T>` storage:

- Datatype schemas and constructor fields.
- Type aliases.
- Import names, extension scopes, and local type names.
- Visible type names.
- Grammar types, declaration text, and reified definitions.

An environment snapshot copies reference handles. It does not copy these payloads.
The first write to a shared table copies that table through `Arc::make_mut`.
A grammar write copies the grammar environment. Its reified definitions retain their existing shared storage.
This is table-level sharing. It is not a new persistent map implementation.

Function calls retain the existing environment selection and restoration path.
Module loading retains the existing transaction and publication steps.
Retained closures still refer to their defining scopes.
The scope collector still follows extension scopes, imports, constructors, and function captures.
No metadata field contains a new reference back to its owner.
The change introduces no new ownership cycle, public runtime API, source protocol, or dependency.

## Semantic checks

The pinned interpreter creates a function environment from the declaration environment.
See `rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java`, lines 289–290.
Its type visibility and import rules remain the reference for this project.
The existing module, extension, private-type, reification, and dynamic-grammar comparison tests remain required checks.

The new reload regression retains functions from a module with a private integer alias and constructor keyword defaults.
A replacement module changes the alias to a string type and changes the default.
The retained functions must use the original metadata. New calls must use the replacement metadata.
A later failed initializer must leave both valid groups intact.
The test checks the error kind and source location.

This change does not extend supported Rascal syntax or alter the call-depth guard.

## Native latency

Three fresh processes per runtime execute the same SpaceTime boot and six later requests.
Each native reply matches the pinned JVM event record.
The latency runs precede profiling and other project tests.
JSON response serialization remains inside the measured request interval.

| Native request median | Owned metadata | Shared metadata |
| --- | ---: | ---: |
| Boot | 91.00 ms | 53.18 ms |
| Initialize | 74.20 ms | 25.15 ms |
| First answer | 85.18 ms | 36.81 ms |
| Select trace | 69.87 ms | 25.82 ms |
| Go live | 69.16 ms | 25.50 ms |
| Pause | 67.68 ms | 24.96 ms |
| Run | 68.06 ms | 25.33 ms |

The selected native first answer improves by 2.31 times.
The new JVM first-answer median is 75.71 ms. The earlier JVM median in this comparison is 76.60 ms.
The shared native runtime is about twice as fast as the JVM on this selected request.
This observation does not establish general Rascal throughput.

Native module loading and application construction remain about 7 seconds.
The median changes from 7,006 ms to 7,092 ms in these runs.
This change targets callbacks. It does not remove first-time grammar parsing.
These application measurements are not CPU-pinned microbenchmarks.

## Profile check

The new Samply first-answer interval contains 78 samples.
The resolved samples no longer show the earlier dominant metadata clone and destruction paths.
The interval is short, and some frames remain unresolved. Absence from this sample is not proof of zero cost.

Callgrind records 309,054,486 instructions for the same first-answer client-request interval.
The previous recorded profile contains 700,799,936 instructions.
This is a reduction of about 56 percent in the complete profiled interval.
The previous profile predates both default-sort and metadata changes.
The fresh latency comparison above isolates the metadata change.
The largest new metadata destruction row contains 166,652 instructions, or 0.05 percent of the interval.
The largest environment selection row contains 265,597 instructions, or 0.09 percent.
These inclusive rows can overlap other rows. Do not add them to estimate total execution cost.

The remaining profile shows allocation, value comparisons, parser restriction preparation, and scope collection.
Parser startup and its state-table memory peak remain separate targets.
This change does not introduce another optimization for those costs.

## Browser and regression checks

All 542 existing native tests and the new reload regression pass.
The terminal Wasm suite passes 2,345 checks. The IDE Wasm suite passes 1,625 checks.
Formatting and Clippy pass with the three existing lint categories allowed.
Reference submodule sources remain unchanged.

The actual Chromium check passes seven SpaceTime checks, including trace selection, Go live, Pause/Run, and close.
All five recorded browser event replies match the pinned JVM event records.
All seven native replies match those records in each of the six comparison processes.
The comparison normalizes only the existing unordered payload fields.
Handler IDs, other list order, text, and patch positions remain significant.

A separate browser timing run uses four answer changes and the production Wasm file.
The first answer callback takes 47.09 ms, compared with 88.14 ms in the preceding browser run.
The later three callback times are 46.50, 61.98, and 57.93 ms.
These are worker callback times. They exclude input dispatch and subsequent frame rendering.
Startup takes 7.12 seconds, compared with 7.05 seconds in the preceding check.
Each browser comparison contains one fresh browser context. It does not establish a stable throughput ratio.

The terminal, IDE, Counter, plain QL, and SpaceTime packages contain identical rebuilt Wasm bytes.
The production file contains 6,303,693 bytes.

## Evidence and reproduction

- [Fresh baseline](../experiments/runtime-performance/d24/baseline/native-jvm-comparison.json).
- [Shared-metadata comparison](../experiments/runtime-performance/d24/shared/native-jvm-comparison.json).
- [Samply summary](../experiments/runtime-performance/d24/profiling/samply-phases-summary.json).
- [Callgrind summary](../experiments/runtime-performance/d24/profiling/callgrind-summary.json).
- [Browser timing](../experiments/runtime-performance/d24/browser/browser-results-timing.json).
- [Actual browser checks](../experiments/runtime-performance/d24/browser/standalone-results.json).
- [Verification record and hashes](../experiments/runtime-performance/d24/verification.json).

Rebuild the standalone SpaceTime package before browser checks.
Run the native and JVM latency comparison without other project tests or builds:

```sh
python3 scripts/build-standalone.py --example spacetime-ql
python3 experiments/runtime-performance/compare.py --output experiments/runtime-performance/d24/recheck
node experiments/spacetime-ql/standalone.cjs
PROFILE=0 PERF_OUTPUT=experiments/runtime-performance/d24/browser-recheck node experiments/runtime-performance/browser.cjs
```

The [profiling report](PROFILING_TOOLS.md#d24-follow-up) gives the commands for separate profile output directories.
The verification record separates the full existing test run from the new focused regression test.
No unsupported case becomes a successful approximate result in this change.
