# Evaluator depth cases

Updated: 2026-11-18.
Status: completed by the coordinating contributor after the delegated work stopped.

## Scope and files

The fixture and runners are in `experiments/evaluator-stack/`.
The delegated contributor created the fixture, native probe, Wasm probe, and Python runner.
The coordinator reviewed those files, added source-hash checks, and completed verification.
The runtime implementation is described in [the stack report](../EVALUATOR_STACK.md).
No public Session, Content, resource, or Wasm ABI interface changed.

## Case families

The fixture covers ordinary functions, closures, implicit and explicit keyword arguments,
called defaults, generic functions, list patterns, constructor defaults, nested lists, and recursive loops.
It also checks effects retained after a call limit, error recovery, and interruption.
Cancellation enters a loop at the selected call depth. A retained closure reads the completed captured updates.
Later commands check that temporary names do not escape and unrelated globals remain unchanged.
The cases check diagnostic sources, regions, and line/column calculations.

Requested depths are 32, 48, 64, 128, and 256.
The selected interpreter guard is 64 active call/default levels.
The higher-depth requests must return `ResourceLimit` at that guard.
A function that evaluates another function or a constructor default can require one extra level.
The expected values account for this distinction.

## Executed checks

| Backend | Result |
| --- | --- |
| Native debug, 2 MiB thread stack | All 250 observations pass |
| Native release, 2 MiB thread stack | All 250 observations pass |
| Production Wasm with `browser-salix` | All 250 observations pass |
| Pinned JVM, finite depths 32, 48, 64 | All 171 observations pass |

The 250 checks include project-specific resource and cancellation behavior.
They are not 250 direct JVM value comparisons.
The JVM suite checks finite values, source regions available through the existing probe, and error recovery.
Cancellation and the interpreter's finite resource guard are outside its reference scope.

Commands, from the repository root:

```sh
python3 experiments/evaluator-stack/run.py --backend native --profile debug --output experiments/evaluator-stack/results/final64
python3 experiments/evaluator-stack/run.py --backend native --profile release --output experiments/evaluator-stack/results/final64-release
python3 experiments/evaluator-stack/run.py --backend wasm --output experiments/evaluator-stack/results/final64-wasm
python3 experiments/evaluator-stack/run.py --backend jvm --depths 32 48 64 --output experiments/evaluator-stack/results/final64
```

The native runner creates an isolated Cargo project under the experiment's ignored build directory.
Its probe creates an explicit 2 MiB thread. Each fresh-session case group runs in a separate process.
An abort is recorded as a failed process. The runner does not replace it with a successful diagnostic.
Final reports contain no failed processes.
Reports record input hashes, runtime source hashes, tools, stack size, and observations.
The runner rejects a runtime source change during execution.
The Wasm report also records the artifact hash.

The JVM runner checks the pinned reference revision and requires a clean reference worktree.
It uses the existing compiled ReferenceProbe and reference classes.
It records the probe hash, classpath hash, Java version, and module hash.
No reference source changed.

## Failures found during implementation

Earlier reports remain under `results/cap64`, `results/cap64-thin-loops`,
`results/return-and-block`, and `results/thin-while`.
The debug failures exposed stack exhaustion in recursive loop bodies.
They required changes to dispatch, argument preparation, block execution, return checking, and loop execution frames.
The final reports supersede those failed attempts.
The frame-reservation report identifies the measured native executables and their prologues.

## Limits

These checks do not prove safety for every possible source shape or host stack size.
The runtime still uses recursive Rust evaluation.
No new heap evaluation stack architecture is selected.
See [the production limits](../EVALUATOR_STACK.md#limits).
