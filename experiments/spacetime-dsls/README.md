# SpaceTime DSL gallery checks

The user requested QL, Kata, Logo, SSLogo, and Meta Logo tabs.
This work leaves the checker study paused.
Each application uses the owned SpaceTime revision `86849238d1977acec6e31021c7a97596e5489a43`.
The semantic reference is Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Reference checks

- `cases.json` and `reference-results.json`: solve, test declarations, UUIDs, function-name patterns, set selection, and map projection.
- `math-*`: decimal mathematics and Logo coordinates.
- `grammar-*`: sequences, label exclusions, and separated repetition.
- `layout-*`: defining-module layouts, start wrappers, keyword definitions, and keyword exclusion.
- `generic-*`: generic contract constructor keywords and the SSLogo alignment closure.
- `message-*`: native Message formatting, errors, and source ranges.
- `matching-*`: initialized variables, repeated bindings, set splices, and parse-tree source metadata.
- `reification-*`: common and local constructor keyword order, with explicit unsupported collision limits.
- `jvm-applications.json`: all five application factories, boot documents, and initialization replies in the pinned JVM.

The JVM helpers check the loaded evaluator class location.
Each comparison runner uses `experiments/checker-feasibility/build/classpath.txt`.
See [the checker study reproduction steps](../checker-feasibility/README.md) for the optional reference build.
Generated Java classes and large application replies remain under the ignored `build/` directory.

The repeated map projection specimen reaches an internal failure in the pinned evaluator.
The Rust runtime rejects that case explicitly. It does not supply a substitute value.
`Set.getFirstFrom` has an undefined deterministic order in the reference library.
Its cases check membership and stability, rather than a particular choice from a multi-element set.
UUID cases check freshness, format, and integer range. They do not compare random values.

## Run

```sh
python3 examples/spacetime-dsls/prepare.py
python3 experiments/spacetime-dsls/run_reference.py
python3 experiments/spacetime-dsls/run_math_reference.py
python3 experiments/spacetime-dsls/grammar-reference.py
python3 experiments/spacetime-dsls/layout-reference.py
python3 experiments/spacetime-dsls/generic-reference.py
python3 experiments/spacetime-dsls/message-reference.py
python3 experiments/spacetime-dsls/matching-reference.py
python3 experiments/spacetime-dsls/reification-reference.py
python3 experiments/spacetime-dsls/run_applications.py --backend jvm
python3 experiments/spacetime-dsls/run_applications.py --backend native
cargo test --locked --all-features
python3 scripts/build-standalone.py --example spacetime-dsls
node tests/spacetime_dsls.cjs
```

`browser-results.json` records the latest browser execution, including failures.
Do not infer success from the presence of that file. Read its `passed` field.
Screenshots remain under `tests/artifacts/`.

The shared Wasm suite executes the scalar, math, and grammar comparison cases.
The browser test uses the actual application frames and worker protocol.
These checks do not establish complete language coverage for every optional SpaceTime demo.

## Integration checkpoint, 2026-11-20

- The full native release suite passes 577 tests with all features enabled.
- The shared Wasm suite passes 2,512 checks. The parser Wasm probes also pass.
- The gallery passes eight browser scenarios, including an event in every DSL and state retention.
- All five native factories, boot documents, and initialization replies pass.
- The selected JVM prerequisite families contain 261 observations. Two reification cases retain explicit Rust limitations.
- The 96-call guard passes 162 stack, interruption, and recovery observations in each checked configuration.
  Release Rust uses a 2 MiB test thread. Debug Rust requires 4 MiB. Wasm uses its existing allocation.
- BetterRascal passes nine build checks, SDK smoke checks, and 94 interface checks in each of Chromium and Firefox.
  Startup animation and GitHub Pages isolation checks also pass.

The full unoptimized debug-suite attempt did not complete. Targeted debug prerequisite and stack checks pass.
Reference programs, license text, and instrumentation patches retain their source whitespace.

## QL source edits from a past state

The trace-layout alignment path calls `Set.getOneFrom`. The runtime now supplies random selection
for lists and sets through the existing entropy host function. Empty inputs throw `EmptyList` or `EmptySet`.
The 55 scalar JVM cases include membership, singleton, and catch checks.
`tests/ql_layout.rs` checks alignment and column propagation in the prepared SpaceTime layout source.

The browser regression selects state 0 after an answer, changes the form title, and commits the new draft.
The commit also requires the static type-matching pass in formal declaration order.
`TypedVariablePattern.next` performs that pass after `AbstractFunction.bindTypeParameters` matches the tuple.
The interpreter now performs the same pass for typed formals.
The ninth generic JVM case reduces this failure to a typed field assignment after a pattern binding.

Run `python3 experiments/spacetime-dsls/run_ql_branch.py` to replay the actual QL callbacks in the JVM.
`QLBranchProbe.java` retains the request sequence. Large reply artifacts remain under ignored `build/`.

Verification after the QL branch fix: all nine gallery browser scenarios pass.
The full native release suite passes 578 tests. The Wasm suite passes 2,525 checks.
The pinned JVM passes all 55 scalar cases, nine generic cases, and the QL callback replay.
The extracted SDK check passes. Gallery, standalone QL, and BetterRascal output use the rebuilt runtime.
