# Location values and browser filesystem preparation

Status: complete on 2026-11-15 for the implemented location scope.
The OPFS interface remains a separate pending host decision.

## Changed files

Runtime:

- `src/location.rs`: owned URI components, optional regions, normalization, display, validation, fields, updates, and ordering.
- `src/command.rs`: location types, literals, interpolation, literal-pattern syntax, and the inert examples tag.
- `src/value.rs`: location values, type matching, display, equality, and escaped loc constructor display.
- `src/types.rs`: location type overlap.
- `src/reification.rs`: location type encoding and reconstruction.
- `src/fields.rs`: location field reads, updates, and definedness.
- `src/session.rs`: location expression, call, update, assignment, and operator dispatch.
- `src/session/locations.rs`: typed location evaluation and diagnostics.
- `src/session/functions.rs`: location calls and declared-value call restrictions.
- `src/session/matching.rs`: explicit rejection of literal location patterns, as in the reference.
- `src/session/patterns.rs`: primitive location values in matching.
- `src/lib.rs`: location module registration.

Checks:

- `tests/locations.rs`: pinned cases, module source checks, and interruption with retained values.
- `experiments/locations/`: reference cases, source fixture, verified observations, diagnostics, environment record, and current source blockers.
- `experiments/locations/browser-storage-probe.cjs`: independent OPFS capability check in a fresh browser context.
- `experiments/locations/browser-storage-results.json`: executed worker result.
- `betterrascal/tests/locations.cjs`: shared Wasm checks.
- `betterrascal/tests/fixtures/location-cases.json` and `location-source.json`: shared input copies.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: test registration.
- `betterrascal/tests/browser.cjs`: five location REPL checks.
- Exercise expectations and generated coverage reports: promote the complete location case.

Documentation:

- `docs/DECISIONS.md`: confirmed D15 and implementation status.
- `docs/LOCATIONS.md`: implemented scope, reference evidence, limits, and browser filesystem preparation.
- `docs/PLAN.md`: current coverage and source blockers.
- `docs/REPL.md` and `betterrascal/README.md`: usage examples.
- `docs/tasks/LOCATION_STUDY.md`: update the earlier pending status.
- This report.

The ignored default Wasm artifacts are rebuilt for both browser interfaces.

## Executed checks

- 123 pinned JVM observations pass. The exact diagnostic check matches 32 errors.
- All 416 native tests pass with all targets and features.
- IDE Wasm passes 1,119 checks. Terminal Wasm passes 1,838 checks.
- Chromium passes 151 checks with no page errors.
- LanguageExercise passes 59 complete cases and reports 23 unsupported cases.
- Native and Wasm exercise values, diagnostics, positions, and stopping phases agree.
- Clippy passes with warnings denied. Rust format passes.
- Both Wasm artifacts are identical and contain 2,345,988 bytes.
- OPFS write, read, reopen, and removal pass in a dedicated worker.
- The reference submodules remain unchanged.

## Interfaces and limits

No public request or response changes. No additional dependency.
The existing parser, evaluator, scopes, collector, and worker remain in use.
Location construction does not access files.
The browser filesystem probe does not install Rascal IO bindings or change editor storage.

Diff next requires ParseTree source support. App next stops at its try statement.
Regex patterns, Webserver dependencies, and other selected library requirements remain.
Location query-parameter maps, host updates, other host schemes, invalid UTF-8 escapes, and IPv6 zones remain explicitly unsupported.
See the implementation report for the exact selected scope.
