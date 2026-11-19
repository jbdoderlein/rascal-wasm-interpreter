# SpaceTime QL in the browser

This example uses the prepared single-level `QLSpaceTimeApp()` application.
It retains the QL grammar, contract, VM, trace, replay, and view.
It excludes the second meta level and saved-image persistence.
The build needs no reference submodule or sibling SpaceTime checkout.

From the repository root:

```sh
python3 examples/spacetime-ql/prepare.py --check
python3 scripts/build-standalone.py --example spacetime-ql
python3 scripts/serve-standalone.py --example spacetime-ql --port 8000
```

Open `http://127.0.0.1:8000`.

## Owned sources

`sources/modules.json` preserves the prepared group of 33 modules.
`sources/dependency-report.json` records the original source hashes, import graph, and adaptations.
`sources/native-workspace.json` adds `projectRoots: {"spacetime": "project"}` for native probes.
`sources/project/` contains the required `tax.myql` input at its original project path.
[provenance.json](provenance.json) records snapshot origins, revisions, and SHA-256 hashes.
The snapshot files preserve their original bytes and notices.

The prepared Layout omits `@memo=maximumSize(16)` as approved by the user.
The prepared VM, App, and View remove saved-image controls, model fields, and persistence operations.
Trace history, replay, drafts, and text state editing remain in the prepared sources.
The entry module removes `QLSpaceTime2App()`, its import, and the image-directory argument.
It imports `Content` and adds `main() = QLSpaceTimeApp()`.
These prepared adaptations remain separate from the raw source pack in `libraries/spacetime/src/`.
The build uses the snapshot for module text.

`prepare.py --check` checks snapshot hashes, module identities, the active source, and the native workspace without file writes.
`prepare.py` also copies the snapshot into `generated/` and writes module files under `generated/modules/`.
It does not repeat source transformations or read external checkouts.
Native probes can use `generated/native-workspace.json` with the adjacent `generated/project/` tree.

## Distribution

The build writes project modules under `dist/src/` and external dependencies under `dist/lib/`.
The browser loads module files on demand. The runtime contains the source from `stdlib/`.
The Wasm binary remains beside `dist/index.html`.
The project input is copied from `sources/project/` to `dist/project/`.

The [launcher](index.html) declares three asset mappings:

- `/salix/` maps to `./assets/salix/`.
- `/spacetime/` maps to `./assets/spacetime/`.
- The pinned Cytoscape CDN directory maps to `./assets/cytoscape/`.

The build copies the owned Salix client from `libraries/salix/assets/`.
It copies layout JavaScript, CSS, and Cytoscape from `libraries/spacetime/assets/`.
It includes Rascal and Salix licenses, the SpaceTime notice, and Cytoscape's license.
Any files in the SpaceTime pack's `licenses/` directory are also copied.
`dist/assets/provenance.json` records the copied asset hashes.
No application asset is copied into the core `runtime/` directory.

The iframe executes application scripts. Content callbacks run in the Wasm worker.
The supplied server sets the required cross-origin isolation headers.
See [Counter deployment](../standalone/README.md) for the headers.

## Check limits

[The dependency report](../../docs/SPACETIME_DEPENDENCIES.md) and [performance report](../../docs/PERFORMANCE.md) describe earlier execution results.
Selected browser checks previously covered answer updates, trace selection, Go live, Pause/Run, and close.
Those records do not establish a new execution result after these packaging changes.
Full standalone builds and browser checks remain pending.
Draft actions, source edits, state edits, and further replay paths still need execution checks.
Saved-image persistence remains deferred.
