# Chained-assignment comparison

Date: 2026-11-19.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`, built from source with Java 11 compatibility.
The JVM helper checks the loaded Evaluator class location.

All 36 selected JVM cases pass. Native Rust and Wasm execute the same commands and compare their results.
The cases include compound and default assignments, target evaluation order, receiver results,
runtime type checks, failed outer writes, return, throw, append, and invalid expression syntax.
Set and map checks use Rascal equality, rather than display order.
One invalid-expression parser range differs. `expectedLanguageRange` records that difference explicitly.

## Reproduce

Prepare the optional reference build and classpath as described in
[the checker study](../checker-feasibility/README.md).
Then run from the repository root:

```sh
python3 experiments/chained-assignment/run_reference.py
cargo test --locked --release --all-features
cargo build --locked --release --example checker_probe
python3 experiments/chained-assignment/run_frontier.py
python3 scripts/package.py --library salix --library spacetime
npm test
npm run test:package
```

The frontier runner requires Linux. It reuses the study's bounded subprocess runner.
It uses the unchanged generated `checker-workspace.json` from the initial study.
It records the workspace hash and writes separate results. It does not replace the initial study records.

## Files

- `cases.json`: sequential commands, session resets, and expected outcomes.
- `reference-results.json`: JVM observations, errors, and source ranges.
- `checker-frontier.json`: unchanged complete-group preparation and loading results.
- `run_reference.py`: pinned JVM comparison runner.
- `run_frontier.py`: bounded checker runner.

Native tests are in `tests/chained_assignment.rs`.
The Wasm suite includes `tests/wasm/chained-assignment.cjs`.
The SDK test runs in Chromium through the packaged worker.
The checker now stops at its `bootstrapParser` tag. No checker execution success is claimed.
