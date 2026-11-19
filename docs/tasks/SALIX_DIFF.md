# Salix Diff implementation task

Status: complete for the selected Diff source and patch target.

## Changed files

Runtime:

- `src/session/parse_tree.rs`: selected Tree declarations and ListRelation carrier.
- `src/session.rs`: native ParseTree import registration.
- `src/session/modules.rs`: selected ParseTree and ListRelation module names.
- `src/session/library.rs`: carrier export and call dispatch.
- `src/session/salix_libraries.rs`: Tree schema registration and native constructor keyword metadata.
- `src/value.rs`: declaration-only constructor metadata.
- `src/session/declarations.rs`: ordinary constructor initialization and central declaration-only execution check.
- `src/session/functions.rs`: constructor metadata initialization.
- `src/fields.rs` and `src/scopes.rs`: test constructor metadata initialization.

Checks:

- `tests/salix_diff.rs`: source patches, dependency cases, and interruption.
- `experiments/salix-diff/`: source fixture, pinned cases, observations, scripts, environment records, next blocker, and license notices.
- `betterrascal/tests/salix-diff.cjs`: shared production Wasm checks.
- `betterrascal/tests/fixtures/diff-library-cases.json` and `diff-source.json`: shared input copies.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: test registration.
- `betterrascal/tests/browser.cjs`: six library and declaration checks.
- Generated LanguageExercise results and coverage report.

Documentation:

- `docs/SALIX_DIFF.md`: implementation scope, evidence, limits, and reproduction commands.
- `docs/STANDARD_LIBRARY.md`: selected library additions.
- `docs/PLAN.md`: completed Diff target and next App target.
- This task report.

Both ignored default Wasm artifacts are rebuilt.

## Executed checks

- JVM dependency baseline: 31 matching observations and five exact diagnostic records.
- Native dependency scope: 26 supported observations and five explicit unsupported Tree cases.
- JVM source baseline: import and 24 function calls pass.
- All 419 native tests pass with all targets and features.
- IDE Wasm passes 1,178 checks. Terminal Wasm passes 1,897 checks.
- Chromium passes 157 checks with no page errors.
- LanguageExercise remains at 59 passing and 23 unsupported cases.
- Native and Wasm exercise values, diagnostics, source positions, and stopping phases agree.
- Clippy passes with warnings denied. Rust format passes.
- Both default Wasm artifacts are identical and contain 2,337,581 bytes.
- The pinned reference submodules remain unchanged.

## Interface changes

No public request, response, module-source, or browser host interface changes.
Constructor metadata gains a private declaration-only flag.
The central constructor execution path rejects those native declarations explicitly.
Ordinary constructors have the flag disabled.
Native ADT import now retains and checks constructor keyword metadata.
No additional Cargo dependency or memory owner is introduced.

## Unresolved issues

Tree construction, parsing, and the multiple-keyword reification cases remain unsupported.
D8's grammar-value storage decision remains unselected.
The source fixture uses unchanged Diff, Core, HTML, Node, Index, LCS, and vis::Text.
It does not run the original App or Counter module.
App still stops at try. Regex patterns and remaining imported declarations follow.
The browser event/DOM interface remains a later confirmed-design task.
OPFS remains on the approved backlog.
