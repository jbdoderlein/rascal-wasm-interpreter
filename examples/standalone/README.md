# Standalone Counter

This example runs the original Salix Counter in Wasm.
The application iframe fills the window. The page needs no IDE or JVM.

From the repository root:

```sh
python3 scripts/build-standalone.py --example counter
python3 scripts/serve-standalone.py
```

Open `http://127.0.0.1:8002`.
The build enables `browser-salix` and writes `examples/standalone/dist/`.

The build reads the owned snapshot at `sources/modules.json`.
It excludes the archived Counter check module from the distribution.
It writes Counter under `src/salix/demo/basic/` and its external dependencies under `lib/`.
The Wasm binary contains the standard-library source from `stdlib/`.
The snapshot preserves original source text, notices, and virtual source URIs.
[provenance.json](provenance.json) records its origin, pinned revisions, and SHA-256 hash.

The output contains these files:

- `index.html`: the launcher.
- `rascal_wasm_interpreter.wasm`: the runtime binary beside the launcher.
- `runtime/`: browser modules without bundled library assets.
- `src/` and `lib/`: module files that load on demand.
- `assets/salix/`: the owned Salix client, license, and asset hashes.
- `LICENSE.salix` and `LICENSE.rascal`: source licenses.

The [launcher](index.html) declares the asset mapping explicitly:

```js
assetRoots: { '/salix/': './assets/salix/' }
```

The build copies assets from `libraries/salix/`.
It does not read reference submodules or a sibling checkout.
`scripts/build-browser-assets.py` requires `--output` and copies assets to that application directory.
It no longer writes default assets under `browser/`.
Callers must supply an application asset directory with `--output`.
The former IDE caller needs this update in the separate IDE repository.
`scripts/build-repl.sh` builds the runtime without copying optional library assets.

Copy the distribution directory to a static host. Keep its relative paths intact.
The host must supply these headers:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

The supplied server sets both headers.
Use HTTPS outside localhost. The worker requires cross-origin isolation and SharedArrayBuffer.
Opening the launcher through `file://` does not supply this environment.

Build and browser execution checks remain required after the packaging changes.
See [the browser API](../../browser/README.md) for source roots and application assets.
