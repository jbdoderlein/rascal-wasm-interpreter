# Shared agent instructions

These instructions apply to all contributors and coding agents.
They do not require a specific provider, model, editor, or agent service.

## Project purpose

Implement a useful Rascal subset in Rust that executes in a browser through WebAssembly.
Build the browser REPL first.
Support module execution and user-defined syntax early.
Treat user-defined syntax as a central requirement when selecting the parser architecture.
Use Salix applications as a long-term feature target.
Do not make Salix support a prerequisite for the initial runtime.
General Java interoperability and the complete Rascal packaging system are outside the requested scope.

## Required rules

- Do not preserve backward compatibility unless the user requests it.
- Remove obsolete paths instead of adding compatibility layers, fallbacks, or migrations.
- Choose the simplest implementation that meets the current requirements.
- Do not add speculative abstractions, configuration, or indirection.
- Explain each architectural decision to the user.
- Obtain user confirmation before you implement that decision.
- Use ASD-STE100 format for user communication, code documentation, and specifications.
- Do not apply that format to scientific papers or text intended for other people.

## Commands

| Purpose | Command |
| --- | --- |
| Check format and lint | `./scripts/check.sh` |
| Run one native test file | `cargo test --locked --test <name>` |
| Run all native tests | `cargo test --locked --release --no-fail-fast` |
| Build the browser REPL | `./scripts/build-repl.sh` |
| Serve the browser REPL | `python3 scripts/serve-repl.py` |
| Build the SDK, then check its Wasm runtime | `python3 scripts/package.py`, then `npm test` |

Compare upstream Rascal tests with [the upstream test runner](experiments/upstream-tests/README.md).

## Read before work

Do not read all of the long documents. Find the parts that apply to the task.

- List the architecture decisions with `grep -n '^## ' docs/DECISIONS.md`. Read the entries that apply to the task.
- Search [the project plan](docs/PLAN.md) and [the source investigation](docs/DISCOVERY.md) for the task area.
- Inspect the current worktree and the relevant reference source.

Use the status in each architecture decision entry.
For language semantics, follow the pinned Rascal interpreter. Do not request a semantic choice when the reference establishes the behavior.
Do not request confirmation again for a decision that the user already approved.
Do not treat a recommendation, diagram, or example as approval of a pending choice.
Record user confirmation in the relevant decision entry before dependent implementation.

## Reference sources

Use `stdlib/` and `libraries/` as the owned source snapshots.
Read their provenance manifests before changing upstream files.
Optional JVM reference checkouts belong in ignored `references/`. They are not production dependencies.
Do not reset, commit, or remove another contributor's changes.
Do not change pinned upstream revisions without an explicit task requirement or user approval.

Separate observed reference behavior from proposed project behavior.
For semantic claims, cite a reference source or a reference test.
State unresolved behavior explicitly.
Do not replace unsupported language behavior with an approximate result.

## Parallel work

Assign each task a bounded scope and an explicit set of writable files.
Avoid concurrent changes to the same file.
Agree on shared data types and interfaces before dependent agents implement them.
Use ordinary repository files for task results and decisions.
Do not require provider-specific commands or hidden conversation history.

Each task report must state the changed files, checks, unresolved issues, and interface changes.
The coordinating contributor must review the changes before integration.

## Verification

Select checks from the changed behavior. Follow [the test strategy](docs/TESTING.md).
For a small language change, run focused native tests and the relevant reference cases.
Reuse verified JVM fixtures when their inputs and reference revision have not changed.
Do not run the full suite or browser checks for every language increment.
Run selected Wasm checks when target-specific behavior can change, or at a feature-batch checkpoint.
Run browser checks when browser integration changes, or at a milestone or release checkpoint.
Run broad regression suites after changes to shared runtime behavior, at milestone or release checkpoints, or on explicit request.
After a failure, rerun the failed checks and affected neighbors first.
Do not repeat passing broad checks without a specific reason. State that reason before the run.

Use selected upstream tests and small comparison cases for supported language features.
Compare values by Rascal semantics.
Do not compare unordered collections by display order.
Check errors and source locations as well as successful results.
Record unsupported cases separately from failures and successful cases.
Do not claim a check passed unless you executed it.
