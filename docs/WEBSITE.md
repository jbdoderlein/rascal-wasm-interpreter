# Runtime website

The runtime repository owns this site. BetterRascal keeps its own repository and Pages deployment.
The site contains three pages:

- `/`: an introduction and a small browser REPL.
- `/examples/spacetime/`: the SpaceTime gallery with QL, Kata, Logo, SSLogo, and Meta Logo tabs.
- `/examples/grammar/`: the [grammar playground](GRAMMAR_PLAYGROUND.md). Its files are in `site/examples/grammar/`.

These paths are relative to the repository's Pages directory:
`https://jbdoderlein.github.io/rascal-wasm-interpreter/`.
All local links, worker URLs, module roots, and asset roots preserve that directory.

## Build and serve

The build requires Rust, the `wasm32-unknown-unknown` target, and Python 3.11 or later.
It uses the owned standard-library and application snapshots. It requires no sibling repository, JVM, release token, or reference checkout.

```sh
rustup target add wasm32-unknown-unknown
python3 scripts/build-site.py
python3 scripts/serve-site.py --port 8000
```

Open `http://127.0.0.1:8000/`. The static output is in `dist/site/`.
The build replaces `dist/` through the runtime packager, then assembles the site.
The two pages share `runtime/`, including one Wasm binary.
The home page does not fetch demo modules or client assets. They load when the user opens an example.
The gallery keeps its ordinary module, project, and asset roots under its example directory.
The output includes runtime and optional application notices.

## Isolation on GitHub Pages

GitHub Pages cannot set the isolation headers required by this runtime.
The site registers `isolation-worker.js` at the site root. It supplies COOP, COEP, and CORP headers for same-origin responses.
The first visit reloads once after the worker takes control. Interpreter startup waits for isolation.
A repeat visit starts directly. A worker update does not reload a running REPL.
There is no offline response cache.

A direct visit to the gallery registers the same root worker.
Its application frames retain their existing script bridge and sandbox.
The local server omits isolation headers so that it exercises this path too.

## Checks

```sh
npm ci
npx playwright install --with-deps chromium
npm run test:site
```

Set `CHROMIUM_PATH` to use an installed Chromium executable.
For Firefox, install the Playwright Firefox build and run `node tests/site.cjs --firefox`.

The browser check serves the output under the actual repository URL prefix, without isolation headers.
It checks first and repeat visits, worker updates, commands, incomplete input, closures, history,
interruption with retained bindings, reset, mobile width, navigation, a QL answer, and direct Kata entry.
Screenshots remain in ignored `tests/artifacts/`.
The separate gallery regression covers the other DSL events and QL branch edits.
`npm run test:grammar-playground` checks the grammar playground. Add `--firefox` to the node command for Firefox.

## Deployment

`.github/workflows/pages.yml` builds and checks the site before it uploads a Pages artifact.
A pushed `v*` SDK release tag, or a manual workflow dispatch, starts deployment (D49).
A push to `main` does not deploy the site.
The `github-pages` environment allows the `main` branch and `v*` tags.
The workflow builds the runtime from the same commit. It does not download a separate release.
No cross-repository secret is required.

In repository settings, Pages must use **GitHub Actions** as its build source.
The source repository remains private. The deployed website and its browser assets are public.
The site does not change the BetterRascal workflow or its SDK release pin.
