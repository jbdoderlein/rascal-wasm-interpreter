# Application document check

Run `node experiments/application-document/browser.cjs` from the repository root.
The test uses BetterRascal's Playwright package and `/usr/bin/chromium`.
Set `CHROMIUM_PATH` to select another executable.

This check uses the production document loader and Content transport with an explicit test backend.
It does not execute a Wasm application.
The twelve checks cover script order, relative module imports, CSS, inline events, opaque frame isolation,
fetch status and headers, serial callbacks, invalid requests, pause and resume, disposal, native diagnostics, and missing scripts.
A script error before the MessageChannel connection must still reach the parent host.
See `results.json` for the executed result.
