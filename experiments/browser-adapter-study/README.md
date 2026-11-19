# Browser adapter study

Date: 2026-11-16.
Status: completed capability study before implementation.
D18 is now confirmed and the [first interactive Content host](../../docs/INTERACTIVE_CONTENT.md) is implemented.

## Purpose

Make the proposed Content boundary reviewable before user confirmation.
Check the current payloads and the required browser isolation mechanism.
Do not change interpreter code, frontend code, or reference submodules.

## Payload checks

Run from the repository root:

```sh
python3 experiments/browser-adapter-study/run.py
```

This command uses the existing pinned JVM build and the current BetterRascal Wasm artifact.
It does not build either runtime.
`BrowserAdapterStudy.rsc` calls the unchanged `counterWebApp()` through local Content Requests.
The dependencies come from the existing Counter source fixture.

The runner executes four JVM commands and verifies their recorded observations.
It executes the three payload commands through the public Wasm evaluation interface.
It compares decoded JSON values. Object order does not affect comparison.
For the initial HTML, it compares parsed tags, sorted attributes, and unchanged text.
This accounts for unspecified map iteration order in `attrs2str`.
It does not discard child order or text differences.

Executed observations:

- The initial response has status `ok` and MIME type `text/html`.
- Its document contains the original Index bootstrap and `/salix/salix.js` reference.
- The initialization payload contains two click handlers, with IDs 1 and 2.
- The initialization command and subscription lists are empty.
- An increment returns a `setText` edit whose contents are `1`.
- All three payloads match under the stated comparisons.

`document.json`, `initial.json`, and `increment.json` contain decoded JVM payloads.
`wasm-document.json` preserves the equivalent Wasm HTML with its different attribute order.
The raw results and environment file identify the sources and Wasm artifact.
The display-string decoder is a probe adapter only. The proposed host must use actual typed values.
The runner does not implement response serialization in the host.

## Browser checks

Run:

```sh
node experiments/browser-adapter-study/sandbox.cjs
```

The probe uses the existing BetterRascal Playwright installation and local Chromium.
A temporary loopback server supplies the same COOP/COEP headers as BetterRascal.
The probe creates an opaque iframe with `sandbox="allow-scripts"`.
Its CSP permits one trusted script through a nonce.
A MessageChannel transfers the result to the parent.

All nine assertions pass in Chromium 157.0.8103.78:

1. The trusted bootstrap executes.
2. The frame cannot read the parent document.
3. A frame network request fails.
4. An application script without the nonce does not execute.
5. An inline event attribute does not execute.
6. The frame origin is opaque.
7. The parent is cross-origin isolated before frame creation.
8. The parent remains cross-origin isolated after frame creation.
9. The prohibited network request does not reach the server.

See `sandbox-results.json` for the recorded result.
This is a browser capability check. It is not a sanitizer test or a complete security review.
It does not check interpreter handles, application disposal, module reload, event ordering, or real Counter DOM updates.
Those checks belong to the proposed implementation acceptance criteria.

## Changed files and interfaces

The study creates only files in this directory.
The coordinator also adds the proposed specification and updates PLAN, DECISIONS, BROWSER_ADAPTER, and DISCOVERY.
There is no production interface change.

Unresolved implementation work includes callback roots, worker operations, response validation, iframe installation, and event lifecycle handling.
D18 subsequently received user confirmation, including the standalone launcher.
