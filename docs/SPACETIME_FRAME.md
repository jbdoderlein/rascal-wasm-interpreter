# SpaceTime application document host

Updated: 2026-11-18.
Status: revised design confirmed on 2026-11-18. The user stated “ok yes I agree”.
The earlier fixed-widget proposal remains withdrawn.

## Confirmed product requirement

The user requires Salix applications to supply and execute their own CSS and JavaScript.
The initial Counter host restriction is not a permanent product requirement.
The earlier iframe policy authorized only the bundled host bootstrap.
It ignored application head content and rejected body scripts and inline event attributes.
D22 replaces that policy for interactive Salix applications. Static Content display remains separate.

## Confirmed direction

Render the application's complete document inside the isolated iframe.
Load its stylesheets, scripts, inline startup code, and widget initialization code.
Preserve the original Salix client and its alien-widget behavior where possible.
Keep the same document host in BetterRascal and standalone pages.
Do not require an application-specific widget marker or a Rust implementation for each JavaScript widget.

Use a small transport adapter for the Salix callback routes.
Requests for initialization and messages pass through the existing MessageChannel to the parent host.
The parent invokes the retained Content callback through the current Wasm worker interface.
Return response data to the application client. Preserve sequential Wasm operations and attachment disposal.
Application scripts also use normal browser resource loading for their assets.

The interpreter remains in the worker. JavaScript in the application frame does not directly manipulate Rust values.
The iframe can execute application code while remaining separate from the IDE document.
Keep that isolation. Removing `allow-same-origin` restrictions is not required for script execution.
Implement the document loader and transport adapter within this confirmed boundary.
Verify asset loading, script order, and lifecycle behavior in a browser before release.

## Browser constraints

- Asset URLs need a defined base or server mapping. Root-relative URLs require separate treatment from relative URLs.
- Opaque frames have a distinct origin. Module scripts and some cross-origin loads require suitable CORS and resource headers.
- Bootstrap installation must preserve application script order and DOMContentLoaded behavior.
- Salix callback requests must reach Wasm instead of an HTTP Rascal server.
- Normal DOM events and captured alien-widget messages retain their different reference queue rules.
- Closing or replacing the attachment must revoke callback access and remove its frame.

These constraints do not require a fixed list of permitted widgets.
Browser APIs that require an origin or user permission remain subject to browser rules.
Native file IO and unimplemented Rascal features remain separate interpreter requirements.

## Earlier capability evidence

The isolated [fixed-widget probe](../experiments/spacetime-frame/README.md) passes 12 checks with real Cytoscape rendering.
Its prepared source specimens also pass JVM/native boot and initialization comparisons.
That probe demonstrates rendering, layout, and message behavior inside an opaque frame.
It does not establish general application script loading or the revised transport architecture.
Its proposed Cyto/View source adaptations are not selected for production.
The sibling SpaceTime source remains unchanged. The production frame now uses the D22 document host.

## Implementation checks

`browser/document-source.js` installs the transport before application scripts.
It preserves the complete document and maps configured asset prefixes.
`browser/frame-bootstrap.js` forwards application callback fetches through the private MessageChannel.
`browser/content-host.js` keeps the existing callback lifetime, pause, and disposal rules.
See [the adapter API](../browser/README.md) for asset loading and deployment constraints.

Executed checks:

- Twelve document checks cover script order, module imports, CSS, inline events, fetch replies, callback sequencing, pause, close, and frame isolation.
- Seventeen standalone Counter checks and fifteen BetterRascal preview checks pass with the original client.
- Actual Wasm plain QL checks pass computed values, rapid input, and conditional visibility.
- The recorded SpaceTime check renders the original layout and Cytoscape. It tests a local panel toggle and a graph message.

The recorded SpaceTime check supplies JVM replies. It does not establish actual Wasm update behavior.
The actual Wasm page passes seven checks: initial rendering, a local panel toggle, an answer update,
trace selection, Go live, Pause/Run, and close. It reports no browser errors.
Seven native replies and five actual browser event replies match the pinned JVM.
The comparison accounts for map and set order in graph payloads.
The [generic function correction](GENERIC_FUNCTION_TYPES.md) and map ordering remove the two interpreter blockers found by this path.
Drafts, QL source edits, and text state edits remain unverified.
No Cyto/View widget markers from the withdrawn proposal are installed.

## Final regression result

The [verification record](../experiments/application-document/verification.json) records the selected result.
All 532 native tests pass with all features enabled.
The terminal Wasm suite passes 2,345 checks. BetterRascal passes 1,625 Wasm checks.
The debug native, release native, and Wasm stack suites each pass 250 checks.
Formatting passes. Clippy passes with the three existing lint categories allowed:
`nonminimal_bool`, `needless_borrows_for_generic_args`, and `items_after_test_module`.
No source lint allowances were added.
Counter, plain QL, BetterRascal preview, and the final SpaceTime browser run pass.
The packaged Wasm artifacts are identical. Reference submodule revisions and sibling SpaceTime source are unchanged.
