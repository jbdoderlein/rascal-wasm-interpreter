# Salix and the browser boundary

Updated: 2026-11-16.
Status: D18 is confirmed. The first Counter host works in BetterRascal and a standalone page.

## Existing Salix separation

`SalixApp[&T]` contains an application ID and a `SalixRequest -> SalixResponse` function.
Its requests are `boot()`, `begin()`, and `message(params)`.
Its responses are a document, commands/subscriptions/patches, or `noop()`.
`makeApp` owns the model and view state in closures.

`webApp` converts Content requests into these internal requests.
It converts internal responses into Content responses.
`standalone` starts or stops a server through `util::Webserver`.
The Counter demo exposes `counterApp()` separately from `counterWebApp()`.
The internal cycle can therefore be tested without starting a server.

## Wasm and browser APIs

A browser Wasm module has linear memory and callable imports and exports.
It has no built-in DOM API.
JavaScript supplies browser functions or installs bindings that call browser APIs.
Rust `wasm-bindgen` and `web-sys` can generate much of this glue.
They do not give a worker access to the DOM.

Our interpreter runs in a worker.
The worker owns the Wasm instance and transfers JSON requests and results through linear memory.
The main thread owns the editor, transcript, and DOM.
The current Wasm import is `host.interrupt_requested`.
The current exported interface evaluates REPL requests and resets the session.
The optional interactive host retains one Content attachment and dispatches local callback requests.
It adds `content_request` for capabilities, invocation, and disposal.

An interactive host can keep application logic in Rascal.
A reusable JavaScript adapter can apply a complete patch and forward events.
It does not need separate application code for each button or model update.
Timers, network requests, and other browser effects also use host APIs.
Their completions can return as messages.
The worker design permits asynchronous browser operations between interpreter calls.
It must not synchronously wait for a DOM operation on the main thread.

## Proposed sequence

1. Complete: selected Content declarations and pure operations needed by App.
2. Complete: Request and Response values and local Rascal callback invocation.
3. Complete: original `counterApp()` cycle in Wasm, with final count 7.
   The original `counterWebApp()` also returns the expected patch through local Content requests.
4. Complete: [interactive Content host](INTERACTIVE_CONTENT.md), confirmed under D18.
5. Complete for Counter: shared iframe adapter, BetterRascal preview, and standalone launcher.

See [the Content runtime report](CONTENT_RUNTIME.md) for executed checks and limits.

The Content dependency is distinct from implementing an HTTP server.
A Content adapter can construct Request values and consume Response values locally.
A Salix-specific adapter can instead use the internal request/reply layer directly.
Both approaches require browser glue. D18 selects Content callbacks for the first host.

The confirmed [host specification](INTERACTIVE_CONTENT.md) defines retention, invocation, serialization, disposal, and module-reload behavior.
The existing tracing collector must retain application callbacks while the host can invoke them.
D18 implements one host root, opaque tokens, typed callback transport, and the selected preview lifecycle.
The [standalone example](../examples/standalone/README.md) uses the same adapter without the IDE.

D10 still governs the current optional static Content display.
Its sandboxed HTML display is not an interactive Salix host.
No change to that display contract is selected here.
OPFS remains on the approved backlog.

## Reference sources

- [Internal Salix application interface](../salix-core/src/main/rascal/salix/App.rsc:43).
- [Content adapter](../salix-core/src/main/rascal/salix/App.rsc:129).
- [Standalone server wrapper](../salix-core/src/main/rascal/salix/App.rsc:194).
- [Counter entry points](../salix-core/src/main/rascal/salix/demo/basic/Counter.rsc:15).
- [Content declarations](../rascal/src/org/rascalmpl/library/Content.rsc).
- [Current Wasm imports and exports](../src/wasm.rs).
- [Worker transport](../betterrascal/src/worker.js).
- [Current static display](../betterrascal/src/js/app.js:215).
