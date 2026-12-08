# Source and distribution notices

This repository is prepared for private distribution.
The original interpreter code is licensed under MIT. See `LICENSE`.
Copied upstream sources, dependencies, and assets retain their own licenses.
A public site exposes each deployed JavaScript, Wasm, Rascal, and asset file.
A private source repository does not restrict access to those deployed files.

## Rascal

`stdlib/` contains pinned Rascal source files with their original notices.
`stdlib/provenance.json` records their source revision and SHA-256 hashes.
`stdlib/licenses/LICENSE.rascal` contains the upstream BSD-2-Clause notice and the notice for older EPL-1.0 files.
The runtime archive includes this source and these notices. Some source modules require unsupported native services.
Inclusion in the archive does not mean that every standard-library module is executable.

## Optional libraries

`src/decimal_math.rs` adapts selected vallang decimal mathematics routines under EPL-1.0.
`licenses/vallang/` retains their notices. Runtime archives include the adapted source and these notices.
The comparison provenance is in `experiments/spacetime-dsls/math-provenance.json`.

`libraries/salix/` retains its BSD-2-Clause license, source notices, and original browser client.
`libraries/spacetime/` records its provenance and includes the Cytoscape MIT license.
See its `NOTICE.md` for the unresolved SpaceTime project license.
`libraries/drambiguity/` retains the Dr Ambiguity BSD-2-Clause license (`licenses/LICENSE.drambiguity`).
Its `assets/` directory contains Bootstrap 4.0.0 and 4.5.3, jQuery 3.2.1, and Popper 1.12.9, each with its MIT license.
Its `provenance.json` records the origin and SHA-256 hash of each file.
The runtime does not embed these optional library sources or client assets.

## Grammar playground editor

`site/examples/grammar/codemirror.js` bundles CodeMirror 6 and its runtime dependencies under MIT.
`site/examples/grammar/codemirror-licenses.txt` contains the license of each bundled package.
`tools/playground-editor/` contains the bundle source and the lock file. The lock file pins the BetterRascal versions.

## Rust dependencies

`Cargo.lock` pins the Rust dependencies. Each runtime archive includes their package metadata and available license files in `licenses/`.
The source repository retains the original notices in the selected upstream fixtures and comparison sources.
BetterRascal keeps its own interface and vendor notices in its separate repository.
