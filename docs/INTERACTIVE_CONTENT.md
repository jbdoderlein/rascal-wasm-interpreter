# First interactive Content adapter

Updated: 2026-11-16.
Status: implemented for Counter and the selected plain QL path under confirmed D18.
BetterRascal and the standalone launcher use the same iframe adapter.

## Current host

D22 replaces the initial restricted patch host described below.
Interactive applications now execute their complete document and original Salix client.
See [D22](SPACETIME_FRAME.md) and [the browser API](../browser/README.md).
The initial implementation details below remain historical evidence.
The static `browser-content` policy is unchanged.

## Target and boundary

Evaluate `counterWebApp()` in BetterRascal and use its existing Content callback.
Show Counter in an isolated preview. Process button clicks locally through the existing Wasm worker.
Keep the pinned Counter, App, Core, and Diff sources unchanged.

Use the Content Request/Response boundary for the first host.
This boundary preserves `webApp` routing and the current JSON event decoder.
Do not add a second Salix-specific Node/Patch encoding to Rust.
Direct `SalixApp.rr` hosting remains a possible later target. Do not implement both interfaces now.

The first implementation targets BetterRascal and a standalone page.
Both launchers use the same browser adapter and worker client.
The standalone page fills its window with the application iframe.
It loads supplied module sources and the Wasm artifact without the IDE.
Provide a minimal HTML example and a source bundle for the pinned Counter.
The terminal REPL continues to evaluate Content as an ordinary value.
It does not retain an invisible preview.

## Observed reference behavior

| Source | Observation |
| --- | --- |
| `App.rsc`, `webApp` | `get("/")` returns the initial HTML document. |
| `App.rsc`, `webApp` | `get("/<id>/init")` returns commands, subscriptions, and the initial patch. |
| `App.rsc`, `webApp` | `get("/<id>/msg", parameters=("payload": json))` decodes an event and returns the next patch. |
| `Index.rsc` | The document loads `/salix/salix.js` and contains an inline startup script. |
| `Diff.rsc`, `diff(Node, Node)` | Patches address the document body. |
| `salix.js`, `step` | Apply the patch, execute commands, update subscriptions, then process another event. |
| `salix.js`, `isStale` | Drop detached targets. For replaced handlers, decode a queued event with the current handler. |
| `Core.rsc`, `apps` | Module globals retain handler and closure encodings independently of the host. |

The [payload study](../experiments/browser-adapter-study/README.md) checks current JVM and Wasm results.
The initial document is equivalent when HTML attribute order is ignored.
The initial and increment JSON payloads match as JSON values.
Counter uses empty command and subscription lists.
Its click decoder is `succeed`. Messages contain `type: "nothing"`, a handler ID, and optional mapper IDs.

## Feature and preview creation

Add an independent, default-off Cargo feature named `browser-salix`.
The existing `browser-content` feature continues to control static HTML display.
Its static iframe keeps scripts disabled, including when both features are enabled.

Add an optional `captureContent` Boolean to an evaluation request.
Its default is false. BetterRascal opts in after it checks runtime capabilities.
A disabled build rejects an explicit capture request before it executes user code.
Normal evaluation remains available without this option.

When capture is enabled, a successful dynamic Content result creates one preview attachment.
The interpreter retains the actual typed value before command-boundary collection.
It returns normal result text plus preview metadata:

```json
{"preview":{"handle":"p1","applicationId":"root","title":"root"}}
```

The handle identifies the attachment. It is distinct from `Content.id` and Salix handler IDs.
Allow one active attachment per session. A new dynamic Content result replaces the previous attachment.
Ordinary results and static Content do not replace it.
Do not deduplicate attachments by application ID.
Do not retain arbitrary REPL result values.

Place the preview in the result entry, with a title and a small Close control.
Do not add a large Evaluate button or a second editor toolbar.
The initial implementation does not interpret `viewColumn` as a multi-pane layout request.

## Ownership and collection

Use one detached scope in the existing session scope store for the attachment value.
Add that scope to the collector roots while the attachment exists.
Reuse the current tracing logic for Data fields, closures, constructors, and module scopes.
Do not add a new Value variant or a second collector.
Retain the attachment evaluator environment for host calls. Restore the REPL environment after each call, including errors.
Variable values remain in their existing defining scopes.

Use monotonic string tokens. Do not expose or reuse a ScopeId as a public handle.
Do not reuse a token after `Session.reset` within the same Wasm instance.
The browser also binds the attachment to the current worker and preview generation.

Disposal removes the host root and then runs normal collection.
Values reachable from REPL bindings or module globals remain live.
Disposal does not clear `Core.apps`, unload modules, or erase user state.
Therefore, closing a preview does not guarantee removal of every Salix handler encoding.

## Worker protocol

Keep the existing input/output buffers and language evaluation export.
Add one `content_request` Wasm export that uses those buffers and returns an output length.
It handles capability discovery, callback invocation, and disposal.
No new Wasm import is required. JavaScript continues to own browser APIs.

Requests:

```json
{"op":"capabilities"}
{"op":"request","handle":"p1","path":"/root/init","parameters":{}}
{"op":"request","handle":"p1","path":"/root/msg","parameters":{"payload":"{\"type\":\"nothing\",\"id\":1}"}}
{"op":"dispose","handle":"p1"}
```

Capability discovery reports whether interactive Content is enabled.
A request constructs a typed `get` value and invokes the retained callback.
It does not interpolate the path, payload, or handle into Rascal source.
Disposal is idempotent and does not call the callback.
Invocation with an expired handle returns `ExpiredPreview` without executing Rascal code.
Transport validation failures return `InvalidRequest`.
These are host diagnostics. They are not new Rascal exception constructors.

A successful callback returns this response envelope:

```json
{"response":{"status":"ok","mimeType":"application/json","header":{},"body":"{\"commands\":[],\"subs\":[],\"patch\":{\"pos\":-1}}"},"output":"","diagnostic":null,"retained":true}
```

`retained` tells if the application can receive the next request. It is `true` after a callback failure.

Use Content Status names. Do not introduce a partial HTTP status-code mapping.
Ordinary Responses supply their text body directly.
JSON Responses serialize their payload through the current JSON writer.
Do not parse Rascal display strings or introduce a second Rust JSON writer.
The outer transport carries a body string. JavaScript parses that string as JSON for Salix replies.

First support default JSON Response options and the value forms used by Counter.
Reject custom formatters, non-default serialization options, file responses, and unsupported payload values explicitly.
Reject integer payloads outside JavaScript's safe integer range before transmission.
Defer real-number payloads until their browser conversion is checked.
Do not truncate values or silently ignore unsupported options.
Response headers remain data. They do not set browser cookies or alter iframe permissions.

## Frame and startup

Use a separate iframe with `sandbox="allow-scripts allow-downloads"` and no `allow-same-origin` permission.
The `allow-downloads` token lets Salix `downloadTextFile` save a file (D46).
Only the bundled adapter bootstrap executes, through a generated CSP nonce.
Do not execute the application document's script elements or inline event attributes.
The adapter replaces Index's server-based bootstrap.
It does not fetch `/salix/salix.js` or start an HTTP server.

Use a MessageChannel between the iframe and its parent.
Check the source window and an attachment nonce during the initial handshake.
Bind the resulting port to one attachment in the parent.
The iframe cannot select another worker handle through a message field.
Close the port when the attachment ends.
The frame has no access to the IDE document or the worker's SharedArrayBuffer.

Startup performs these operations:

1. Invoke the Content callback with `get("/")`.
2. Parse the HTML document in an inert document.
3. Install the supported body structure in the preview. The frame's body is the Salix patch root.
4. Invoke the callback with `get("/<applicationId>/init")`.
5. Validate and apply the initial patch. Enable event dispatch after this step.

Use DOM operations and text nodes for patches. Do not evaluate code from patch fields.
Support Counter's ordinary HTML elements, text, click handlers, and required patch edits first.
Reject unsupported body elements, attributes, decoder names, or edit forms before applying a reply.
Do not remove body nodes silently, because removal would change patch indices.
Head scripts do not become application code. Custom JavaScript and external assets are outside the first target.
Network connections, nested frames, objects, form submission, and top-level navigation remain blocked.
The independent sandbox probe checks the basic browser mechanism. It is not a complete adapter security review.

## Ordering, errors, and lifetime

The parent serializes REPL operations and callback requests through the same worker.
There is at most one Wasm call at a time and one callback request awaiting a reply.
The frame retains queued DOM events locally until it can process the next event.
Follow the pinned client's stale-target and handler-replacement rules before dispatch.
Apply a validated reply before sending the next event.
Reject nonempty command or subscription lists explicitly in the first Counter host.
Do not execute part of a reply and then discover an unsupported effect.

| Trigger | Required behavior |
| --- | --- |
| A normal REPL command | Pause event dispatch during the command. Resume if the attachment remains valid. |
| An editor change | Keep the last loaded application. Events do not load editor source. |
| A successful module-group replacement or active-module change | Dispose the attachment before the new command executes. A new dynamic Content result can create its replacement. |
| A failed module rebuild | Preserve the last valid application value and freeze its frame. Block events until a valid evaluation restores the group. |
| Close or replacement | Revoke the handle, close the port, and discard queued events. |
| Close during an active callback | Close the UI immediately. Request cooperative interruption, then dispose the retained value when the call returns. |
| Callback failure in an event | Drop the event, report its diagnostic, and continue. The result has `retained: true`. |
| Callback failure at the start, interruption, resource limit, response validation failure, or patch failure | Revoke the attachment and keep a frozen view with its diagnostic. Preserve the REPL context and completed assignments. |
| Reset or worker failure | Close the preview and invalidate all its messages. Reset discards the session under D4. |

Do not retry a failed callback automatically. Rascal assignments can already have changed the model.
To create a fresh model, evaluate the application factory again.
Evaluating a retained Content value reuses its current callback state.
Discard queued requests and late replies for a previous worker, handle, or preview generation.

## Implementation and acceptance order

1. Add the feature, attachment root, typed invocation API, and worker operations.
2. Check capture, disposal, interruption, reload, and expired-token behavior in native Rust and Wasm.
3. Add the isolated iframe, MessageChannel, supported DOM patching, and `succeed` click decoder.
4. Supply the pinned Counter dependencies as a reviewable BetterRascal example.
5. Add a standalone Counter page with a minimal HTML launcher and explicit module sources.
6. Check initial 0, ten rapid increments, three decrements, and final 7 in both launchers in Chromium.
7. Check queued events, close/reset/replacement, blocked application scripts, and IDE isolation.
8. Re-run static Content and normal REPL checks with both features disabled and enabled.

Input decoders, mapped components, commands, subscriptions, SVG, custom JavaScript, assets, and OPFS are later increments.
Do not claim general Salix compatibility from the Counter preview.

## Implementation results

The [standalone guide](../examples/standalone/README.md) contains build commands and the minimal HTML launcher.
The [browser API guide](../browser/README.md) describes both embedding functions.
`launchSalix` creates its own worker. `mountContent` uses an existing runtime, as BetterRascal does.
The target element controls the iframe size. The standalone example fills the window.

Runtime changes are in `src/session/interactive_content.rs`, `session.rs`, `scopes.rs`, `session/modules.rs`, and `wasm.rs`.
The host reuses the JSON writer through a small internal entry point in `session/json_library.rs`.
The public additions are the capture API, typed callback API, preview metadata, and `content_request` export.
The Wasm import remains `host.interrupt_requested`.

The browser modules are in `browser/`. The build copies them into BetterRascal and the standalone package.
The obsolete BetterRascal worker implementation is removed.
The standalone package contains unchanged pinned Counter sources and licenses.
It also contains flat `.rsc` files that can be opened together in BetterRascal.

The [check record](../experiments/interactive-content/checks.json) stores counts and artifact hashes.

Executed checks on 2026-11-16:

| Check | Result |
| --- | --- |
| Native suite, all features | 452 tests pass |
| Additional collector-root lifetime test | Pass |
| Disabled-feature capture test | Pass, no module initialization or command effects |
| Selected native interactive tests | 13 pass, including original Counter boot/init/increment |
| BetterRascal Wasm, default / both features | 1,574 / 1,603 checks |
| Terminal Wasm, default / both features | 2,293 / 2,322 checks |
| Existing BetterRascal Chromium, default / both features | 175 / 177 checks |
| Real BetterRascal Counter preview | 15 checks, `0 → 10 → 7`, reload, close, reset |
| Real standalone Counter | 17 checks, `0 → 10 → 7`, full-window frame, error display, disposal |
| Browser adapter and worker mock checks | Pass |
| Language exercise | 63 matched, 19 unsupported, all 82 native/Wasm outcomes agree |
| Format and Clippy with warnings denied | Pass |

The native and browser checks distinguish callback errors from host validation errors.
Callback diagnostics keep their source. Host validation diagnostics use `content:///request`.
Request paths and parameters pass as typed string data, including strings that resemble source code.
Close and reload remove host roots. Values retained by Rascal bindings remain valid.

The browser integration checks make no HTTP requests for Salix event routes or the original Salix script.
The standalone check loads no IDE assets.
Parent pages still require COOP/COEP headers for the current shared interrupt flag.
An iframe on a non-isolated third-party page does not supply that requirement.
The [local server](../scripts/serve-standalone.py) supplies the required headers.

The checked first target is Counter. Other decoders, mapped components, properties, commands, subscriptions, SVG, assets, and OPFS remain unsupported.
Unsupported effects cause diagnostics before DOM edits. No application scripts execute.

## Sources and study

- [Content boundary](../salix-core/src/main/rascal/salix/App.rsc:129).
- [Original browser ordering and event queue](../salix-core/src/main/rascal/salix/salix.js:389).
- [Body patch contract](../salix-core/src/main/rascal/salix/Diff.rsc:50).
- [Index bootstrap](../salix-core/src/main/rascal/salix/Index.rsc).
- [Persistent handler encodings](../salix-core/src/main/rascal/salix/Core.rsc:59).
- [Current scope collector](../src/scopes.rs:94).
- [Current worker and Wasm transport](../src/wasm.rs).
- [Payload and sandbox study](../experiments/browser-adapter-study/README.md).

## Plain QL increment

On 2026-11-17, the plain QL standalone page passes real Wasm calculations and queued input checks.
The adapter supports table structure, selected input types, value and checked properties, and targetValue events.
It forwards mapper IDs through the existing payload field.
The frame rejects application scripts, alien widgets, nonempty commands, and nonempty subscriptions.
See [the QL report](../experiments/plain-ql/README.md) for executed results.
