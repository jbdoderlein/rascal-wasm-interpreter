# Static Content in the browser

Decision D10 is confirmed on 2026-11-08.
The user approved the default-off `browser-content` feature and sandboxed static display.

The [Content runtime extension](CONTENT_RUNTIME.md) adds Request values, local callbacks, and file/JSON Response values.
The following sections describe the optional static display.

The initial scope is `Content::html(str)` and `Content::plainText(str)`.
These functions create Rascal `Content` values. They do not start a server.
The static subset also supports `plain`, static `response` overloads, `content(Response)`, and the Status constructors.
Typed bindings and field access work for the supported `Content`, `Response`, and `Status` values.
The normal result text remains available.

```rascal
import Content;
html("\<h2\>Hello from Rascal\</h2\>");
plainText("This is plain text.");
```

Escape angle brackets in Rascal strings. Unescaped angle brackets introduce interpolation.

## Feature flag

The default build displays result text.
Build the optional HTML display with:

```sh
./scripts/build-repl.sh --features browser-content
python3 scripts/serve-repl.py
```

The flag controls structured display output. It does not interpret ordinary strings as HTML.
The browser displays HTML in an iframe with an empty sandbox permission list.
Scripts cannot run or access the REPL document.
Inline CSS is permitted. External resources, nested frames, and network connections are blocked.
Plain-text content uses text output.
No runtime value handle passes to the browser. Reset and collection retain their current ownership rules.

## Limits

This feature supports static string content only.
File and JSON response display, HTTP transport, JavaScript execution, and browser Salix events require further work.
Request values and local Rascal callback calls are implemented independently of this display.
It does not expose browser APIs to arbitrary Rascal functions.
Content keyword defaults are available. The complete Content host behavior remains outside this increment.

The original [Content module](../rascal/src/org/rascalmpl/library/Content.rsc) supplies the value and wrapper semantics.
The browser iframe is the host adaptation approved in [decision D10](DECISIONS.md#d10-optional-browser-display-for-content).

## Executed checks

These counts describe the initial static display increment. See [the runtime extension](CONTENT_RUNTIME.md) for current checks.

All 19 pinned JVM Content observations match in native Rust and production Wasm.
The six native Content tests pass with the feature disabled and enabled.
The complete native suite passes 226 tests in both configurations.
The production Wasm runtime passes 764 checks in each configuration.
Chromium passes 208 checks with the default build and 213 with the feature enabled.
These checks include visible HTML, iframe permissions, disabled scripts, blocked resources, literal plain text, and retained session state.
Formatting and Clippy with warnings denied pass.

The default Wasm artifact is 1,332,934 bytes. The enabled artifact is 1,338,788 bytes.
Both require only the existing `host.interrupt_requested` import.

Repeat the browser feature checks:

```sh
cargo test --locked --test content
cargo test --locked --features browser-content --test content
./scripts/build-repl.sh
node scripts/repl-wasm-smoke.cjs
node experiments/browser-checks/run.cjs
./scripts/build-repl.sh --features browser-content
BROWSER_CONTENT_EXPECTED=1 node scripts/repl-wasm-smoke.cjs
BROWSER_CONTENT_EXPECTED=1 node experiments/browser-checks/run.cjs
```

The environment variable selects the expected build in the checks. The Cargo feature controls the actual runtime capability.
The [Content fixtures](../experiments/reference/content-cases.json) and [JVM observations](../experiments/reference/content-results.json) preserve the reference values.
