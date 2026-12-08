# Test strategy

Updated: 2026-11-22, after the user's request to reduce repeated local test runs.

Use the smallest set of checks that verifies the change and its affected dependencies.
The default development loop uses native Rust. Browser execution is not required for each language feature.
Native success does not establish browser compatibility. Verify each target at the appropriate checkpoint.

## Select checks by change

| Change | Default checks | When to widen the checks |
| --- | --- | --- |
| Small parser, grammar, or evaluator feature | New native cases and affected existing tests. Use reduced JVM comparisons for unresolved semantics. | Add selected Wasm cases if the change affects recursion, stack use, integer widths, memory limits, or target-specific code. Otherwise, check Wasm after a batch of related features. |
| Shared value, type, scope, dispatch, or parser-engine behavior | Native tests for the affected consumers. | Run the broad native suite once the change is stable if its effects cross feature boundaries. Add selected Wasm checks for target risks. |
| Wasm ABI, host imports, or runtime build features | Relevant Wasm checks, normally under Node. | Check the actual browser when the browser host or worker protocol is affected. |
| Worker, interruption protocol, resource loading, DOM, iframe, event, or isolation behavior | Focused browser scenario and affected protocol tests. | Use both browsers when their behavior can differ, or at a milestone or release checkpoint. |
| Documentation only | Review links and run a diff check. | Run code only if the documentation change also changes an executable input. |
| Milestone, SDK release, or deployment | Broad checks for the affected deliverable, including its required browser targets. | Do not rerun an unrelated application gallery unless the change can affect it. |

Node executes the actual Wasm binary and can check language results, diagnostics, and ABI behavior.
It does not check browser workers, DOM operations, browser fetch rules, or iframe behavior.
Do not repeat the same language corpus in two browsers for a small Rust-only change.

## Reuse evidence

Keep verified JVM fixtures for unchanged inputs and the same pinned reference.
Run new or changed comparison cases. Rerun an existing fixture when its validity is in doubt.
Do not rerun all JVM probes for each implementation correction.

After a failure, correct the cause and rerun the failed checks and affected neighbors.
Repeat a broad run only when the correction can affect its other results or unresolved evidence requires it.
A new source edit alone does not require every test level to run again.
Coordinate agent checks to avoid duplicate builds and test runs.
Do not download browser binaries for work that does not require a browser check.

Report the checks actually executed and their limits.
Keep the last broad checkpoint separate from the focused checks for the current change.
An untested target remains unverified; do not count it as a failure or a pass.

Use the [upstream test runner](../experiments/upstream-tests/README.md) to
compare unchanged Rascal modules with the pinned JVM. Run only the modules
needed for the change. Use the pilot to measure coverage across several
language areas.
