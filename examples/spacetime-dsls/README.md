# SpaceTime DSL gallery

This page contains five tabs. Each tab starts an independent SpaceTime application inside a Content iframe.
An application starts on its first visit. Switching tabs preserves its worker, trace, and model.

| Tab | Source contract | Program |
| --- | --- | --- |
| QL | `spacetime::demo::ql::App`, with the prepared QL environment | `ql/tax.myql` |
| Kata | `spacetime::demo::kata::Env` | `kata/person.kata` |
| Logo | `spacetime::demo::logo::Env` | `logo/c0.logo` |
| SSLogo | `spacetime::demo::logo::SSEnv` | `logo/c1.logo` |
| Meta Logo | `spacetime2` with Logo's contract | `logo/c0.logo`, with an outer control language |

## Build and run

From the repository root:

```sh
python3 scripts/build-standalone.py --example spacetime-dsls
python3 scripts/serve-standalone.py --example spacetime-dsls --port 8000
```

Open `http://127.0.0.1:8000`.
The server supplies the isolation headers required by the Wasm runtime.
The URL fragments `#ql`, `#kata`, `#logo`, `#sslogo`, and `#metalogo` select a tab directly.
Arrow keys, Home, and End select tabs from the keyboard.

The build needs Rust, the `wasm32-unknown-unknown` target, and Python 3.11 or later.
It uses owned sources and assets. It does not require the sibling SpaceTime repository or a JVM.

## Sources and adaptations

The build combines the tested persistence-free QL snapshot with the owned SpaceTime library pack.
`src/browser/` contains four small entry modules. QL reuses the existing prepared entry.
`prepare.py` collects the required source closure. It validates the pinned SpaceTime hashes.
`provenance.json` records the added program files and stylesheets at the same SpaceTime revision.
Only the selected modules load in the browser. Unvisited tabs do not create workers or frames.

The prepared sources retain the approved removal of saved-image persistence and the layout memo annotation.
The new entry functions add each DSL's stylesheet.
The prepared Logo copies qualify `class`, `min`, and `max` with `salix::HTML::`, as the user approved.
The HTML and SVG declarations have identical bodies. General ambiguous import ordering remains unsupported.
The library snapshots remain unchanged.

Meta Logo uses the original `spacetime2` contract. It contains two SpaceTime levels in one application frame.
It does not substitute a single-level Logo application.

## Distribution

The build writes `dist/index.html`, the gallery files, a shared Wasm binary, runtime modules,
Rascal module files under `src/` and `lib/`, program resources under `project/`, and application assets.
Each application iframe uses the existing Salix client, SpaceTime layout scripts, and Cytoscape.
The distribution includes the applicable source and asset notices.

To produce native probe inputs:

```sh
python3 examples/spacetime-dsls/prepare.py
cargo build --locked --release --features browser-salix --example workspace_probe
target/release/examples/workspace_probe examples/spacetime-dsls/generated/Logo.json 'main();' --content
```

Generated files are local build output. The production page fetches ordinary module files on demand.

## Verification

The [comparison records](../../experiments/spacetime-dsls/README.md) describe the checks and their limits.
Run the browser integration check after building:

```sh
node tests/spacetime_dsls.cjs
```

The check requires Node.js, Playwright, and Chromium.
The default Chromium path is `/usr/bin/chromium`. Set `CHROMIUM_PATH` for another installation.

The browser check passes all five DSL events, tab state retention, keyboard selection, and direct URL selection.
Each tab shows the supplied logo during startup. Hidden panels do not consume the iframe readiness deadline.
Run `npm run test:loading` for the shared animation and hidden-frame checks.
