# D13 frontend and transport integration

Status: frontend changes are ready for integration. Runtime verification remains pending.
Decision: [D13](../DECISIONS.md#d13-workspace-module-dependencies), confirmed on 2026-11-08.

## Changed files

- `src/wasm.rs`: Deserialize `workspace.active` and `workspace.modules`. Call the shared runtime API. Reject the obsolete `module` request field.
- `betterrascal/src/js/app.js`: Submit all open editor files and the active source URI. Retain pending active module metadata for existing status tracking.
- `betterrascal/src/worker.js`: Forward the workspace request to Wasm.
- `betterrascal/tests/wasm.cjs`: Update requests. Add dependency reload, retained closure, failed rebuild, source location, and invalid request checks.
- `betterrascal/tests/browser.cjs`: Add imports between tabs, dependency edits, failed rebuilds, retained closures, REPL preservation, and reload checks.
- `scripts/repl-wasm-smoke.cjs`: Add workspace transport cases to the minimal REPL smoke test.
- `tests/modules.rs`: Update API calls to module record arrays.
- `tests/salix_prerequisites.rs`: Update API calls to module record arrays.
- `docs/tasks/MODULE_WORKSPACE_UI.md`: Record interfaces, checks, and remaining work.

`tests/content.rs` needs no API update. It contains no workspace API calls.
Existing fixture comparisons and semantic expectations remain unchanged.
No UI controls, runtime files, parser files, or reference submodules changed in this task.

## Interfaces

The request contains `source`, `code`, and optional `workspace`.
A workspace contains `active: sourceURI` and `modules: [{source, code}, ...]`.
Regular requests retain their existing `source` and `code` fields.
The request has no compatibility path for `module`.
The response retains the existing optional `module` status.
A failed workspace load returns `module: null`.

The runtime owner must export `ModuleSource` from the crate root.
Its public `source` and `code` fields have type `String`. It must implement `Deserialize`.
The expected API is:

```rust
Session::evaluate_workspace_with_interrupt(
    source: &str,
    code: &str,
    active_source: &str,
    modules: &[ModuleSource],
    interrupt: &dyn Fn() -> bool,
) -> WorkspaceEvaluation
```

The frontend uses editor source URIs without a separate module-name resolver.
The runtime resolves imports and validates source records under D13.
The frontend retains `pending.module` only for active tab status and submitted source tracking.
The worker sends `workspace`, not this pending metadata.

## Executed checks

- All five changed JavaScript files pass `node --check`.
- Changed Rust files pass `rustfmt --check --edition 2021`.
- An isolated Node VM check passes for command and reload requests from the actual `submit` function.
- That check verifies all open source records, the active URI, and pending active metadata.
- An isolated worker check passes with a mock Wasm transport. It checks workspace and regular request JSON and response forwarding.
- `cargo test --locked --test modules --test salix_prerequisites --test content` fails during runtime compilation.
- `cargo build --locked --release --target wasm32-unknown-unknown --lib` fails during compilation.

The native failure reports a missing `ExprKind::Reify` match arm in `src/session.rs:795`.
The Wasm failure also reports the missing crate-root `ModuleSource` export.
These files belong to other task owners. This task does not change them.

## Remaining integration checks

The runtime owner must update `tests/ide_module_reference.rs:26` to use a module record array.
That file is outside this task's writable scope. No other external native workspace callers were found.

After the runtime API is ready, repeat the native tests and production Wasm build.
Build both REPL Wasm artifacts before their smoke tests.
Run `node scripts/repl-wasm-smoke.cjs` and the BetterRascal Wasm and browser suites.
Repeat the Content checks with `browser-content` enabled.
The added integration cases did not run against a new production artifact during this task.
The isolated VM checks do not establish language semantics or browser behavior.

The dependency tests use ordinary imported public functions.
The reference import implementation is `rascal/src/org/rascalmpl/semantics/dynamic/Import.java`.
Reload, failed rebuild preservation, and retained dependency scopes follow approved D13.
No additional architecture decision is required.

## Private function visibility correction

The reference agent reports that the pinned JVM permits qualified access to private functions.
Unqualified access still reports `UndeclaredVariable`.
`tests/modules.rs` contained the only explicit qualified-private rejection found in native and browser tests.
Its expectation now requires `demo::Main::hidden()` to return `4`.
The same test retains unqualified private function and private global rejection checks.
The browser suite now checks `Main::hidden()` success and `hidden()` rejection.
Existing module fixtures test only unqualified private rejection. Those fixtures remain unchanged.
No explicit qualified-private rejection claim was found in the current D11 decision text.
The runtime owner can review other D11 documentation for that claim.
The corrected semantic tests await runtime integration. JavaScript syntax and Rust formatting checks pass.

## Coordinating integration

The coordinating contributor integrated and reviewed the transport changes.
The old request field is rejected. All current module requests use `workspace: {active, modules}`.
Native module, production Wasm, and Chromium checks pass for the integrated default build.
The current [implementation report](../MODULES_REIFICATION.md) records source behavior and limits.
