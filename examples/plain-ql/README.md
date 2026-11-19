# Plain QL in the browser

This example runs the prepared plain QL application through Salix and Wasm.
It retains the QL grammar and embeds the original tax program in a Rascal string.
It does not require the SpaceTime harness, a JVM, or a sibling checkout.

From the repository root:

```sh
python3 examples/plain-ql/prepare.py --check
python3 scripts/build-standalone.py --example plain-ql
python3 scripts/serve-standalone.py --example plain-ql --port 8003
```

Open `http://127.0.0.1:8003`.
Select the third checkbox to show the numeric questions.
Enter a selling price and private debt. QL calculates the value residue.

## Owned sources

`sources/modules.json` preserves the prepared group of 15 modules.
`sources/dependency-report.json` preserves the original dependency and adaptation evidence.
[provenance.json](provenance.json) records snapshot origins, pinned revisions, and SHA-256 hashes.
The snapshot retains source text and existing notices.

The prepared App and Base remove unused SpaceTime imports and the contract factory.
They use Salix `makeApp` and `withIndex` directly.
The Base embeds the unchanged tax program. The prepared grammar retains its productions.
These adaptations are inputs to the build. Preparation does not repeat the source transformations.

`prepare.py --check` checks snapshot hashes, module identities, and the active source without file writes.
`prepare.py` also recreates `generated/modules.json`, `generated/dependency-report.json`, and `generated/modules/` for local probes.
The script reads only owned snapshot files. It does not inspect Git revisions or external checkouts.
Edit the snapshot and its provenance together when an application change requires new prepared sources.

## Distribution

The build writes `dist/src/plainql/` and external dependencies under `dist/lib/`.
The browser requests module files on demand. It does not fetch `modules.json`.
The runtime contains the owned standard-library source from `stdlib/`.
The Wasm binary remains beside `dist/index.html`.

The [launcher](index.html) maps `/salix/` to `./assets/salix/` explicitly.
The build copies the client and license from `libraries/salix/`.
No library asset is copied into the core `runtime/` directory.
The distribution includes Rascal and Salix licenses.
The prepared SpaceTime-derived files retain their existing notices.
This example does not assign a new license to those files.

Serve the distribution with the cross-origin isolation headers supplied by `serve-standalone.py`.
See [Counter deployment](../standalone/README.md) for the required headers.

## Check limits

[The execution report](../../experiments/plain-ql/README.md) records earlier JVM, Wasm, and browser comparisons.
Those records do not establish a new execution result after these packaging changes.
The historical JVM runner can require external reference checkouts. It is outside the standalone build.
Full standalone builds and browser checks remain pending.
Passing this application does not establish complete Rascal or Salix support.
