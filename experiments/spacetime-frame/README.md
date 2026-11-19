# SpaceTime frame capability probe

Status: isolated prototype of the earlier fixed-widget proposal. That proposal is withdrawn.
The revised D22 target permits application-provided CSS and JavaScript.
This probe remains rendering and event evidence. Its source rewrites are not selected for production.
See [the proposal](../../docs/SPACETIME_FRAME.md).

Run from the repository root:

```sh
python3 experiments/spacetime-frame/run.py
```

The command checks source and asset hashes, prepares the existing example, and executes:

- Six JVM observations with the proposed Cyto and View source copies.
- Native Content factory, boot, and initialization with those same copies.
- Boot and initialization comparisons against the JVM. The initialization data also matches the original prepared example.
- Twelve Chromium checks in an opaque iframe with a real Cytoscape renderer.

The browser uses recorded JVM replies. Its later graph edits are explicit test data.
It does not execute the Wasm application or invoke Content callbacks.
The probe covers panel toggle, drag, reset, real canvas clicks, graph updates, parents, positions,
highlight, viewport preservation, captured widget messages, current handlers, box exclusion, listener count, and disposal.
The parent cannot read the frame DOM. Document scripts and inline initialization do not execute.
No CDN asset or application resource is fetched by the frame.

`modules/` contains proposed source specimens. They are not installed by the production preparation script.
The copies retain graph state and event data. They replace generated script code with explicit host markers.
`source-adaptation.json` records their input and output hashes.
The original sibling SpaceTime source remains unchanged.

`assets/` contains Cytoscape 3.23.0, its license, and the selected SpaceTime CSS and layout source.
`assets/provenance.json` records origins, versions, sizes, and SHA-256 values.
The prototype embeds those fixed trusted assets with a nonce. Production lazy asset loading is not implemented here.

`comparison.json`, `reference-results.json`, `native-results.json`, and `results.json` record executed checks.
`prototype.png` shows the recorded application and a graph update from the test.
It is not a screenshot of a live Wasm SpaceTime application.
The ignored `build/` directory contains compiled probe code, logs, and the explicit native workspace bundle.
