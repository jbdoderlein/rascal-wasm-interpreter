# Content values and local callbacks

Updated: 2026-11-16.
Status: the selected D10 runtime extension is implemented.
The subsequent [D18 host](INTERACTIVE_CONTENT.md) now supports the selected Counter preview and standalone page.

## Implemented behavior

`import Content;` supplies the selected pinned declarations and pure helper functions.
`import util::Webserver;` supplies those Content declarations and the server function signatures.

- Construct all five Request variants and all 13 Status variants.
- Read and update Request paths, Body callbacks, and common keyword fields.
- Construct static `content(Response)` and dynamic `content(str, Response(Request))` values.
- Invoke `.callback(request)` through the ordinary Rascal function evaluator.
- Read and update Content fields, `title`, and `viewColumn`.
- Construct ordinary, file, and JSON Response values.
- Use the selected `response` overloads, `html`, `plainText`, `plain`, and `file` helpers.
- Use `mimeTypes`, `Body`, `ViewColumn`, and the view-column helpers.
- Store the selected Content constructors and helpers in typed function variables.
- Match the selected constructor patterns, including both Content arities.

Defaults follow the reference declarations. For example, an unset dynamic title follows the current application ID.
JSON response options and formatter closures remain Rascal values.
Constructing a file response does not read a file.
Constructing a JSON response does not serialize or transmit its payload.
A missing field on another variant throws the structured `NoSuchField(str)` exception.
The selected failed view-column calls throw `CallFailed(list[value])`.

```rascal
import Content;
Content app = content("example", Response(Request request) {
  return plain(request.path);
});
app.callback(get("/hello")).content; // "/hello"
app.title;                         // "example"
response(42).val;                  // 42
```

## Ownership and module behavior

Content uses the existing `Value::Data` representation.
Constructor metadata selects the correct field declaration by arity.
No new runtime handle or memory owner is introduced.
The existing scope collector traces callbacks in positional fields and keyword values.

A retained callback keeps its original module scope after a successful reload.
New callbacks use the replacement module.
Interruption preserves completed callback assignments and the session context.
Native defaults use the defining module or REPL scope.
Content aliases remain available when loaded functions execute after module initialization.
An explicit REPL import remains available after an unrelated module changes.

## Original Counter checks

The [Counter wrapper](../experiments/content-runtime/modules/CounterChecks.rsc) calls unchanged pinned Salix sources.
The fixture contains App, Counter, Node, Core, Diff, HTML, Index, LCS, and `vis::Text`.
The runner checks the copied sources against the reference worktrees.

The internal check performs these operations:

1. Construct `counterApp` and call `boot()` and `begin()`.
2. Register increment and decrement handlers through the Salix API.
3. Send ten increment messages and three decrement messages.
4. Check that the initial document contains `0`.
5. Check that the final document and final text patch contain `7`.

The Content check calls the original `counterWebApp()` callback.
It sends local requests for `/`, `/root/init`, and `/root/msg`.
It supplies a JSON event payload through the original JSON library path.
The response patch contains `1` after one increment.
The check reads the Response payload directly. It does not implement HTTP or browser events.

Both checks match the pinned JVM in Rust and Wasm.
They establish the selected Counter execution path. They do not establish support for every Salix application.

## Reference and regression checks

The [reference suite](../experiments/content-runtime/cases.json) has 110 commands and 13 exact diagnostic records.
The Rust comparison checks values, error kinds, source URIs, and diagnostic spans.
It matches 109 reference outcomes. One additional JVM success records an explicitly unsupported native global mutation.
The shared Wasm suite checks these values and the selected callback lifecycle cases in both browser interfaces.
The Counter reference suite has three successful commands, including its import.

The [check record](../experiments/content-runtime/runtime-checks.json) stores the final commands and counts.

Final checks on 2026-11-16:

| Check | Result |
| --- | --- |
| Complete native suite, all features | 439 tests passed |
| Selected Content native tests, default build | 13 tests passed |
| BetterRascal Wasm, default and enabled display | 1,569 checks per build |
| Terminal Wasm, default and enabled display | 2,288 checks per build |
| BetterRascal Chromium, default / enabled | 175 / 177 checks |
| Terminal Chromium, default / enabled | 208 / 213 checks |
| User language exercise | 63 matched, 19 unsupported, no regression |
| Formatting and Clippy, warnings denied | Passed |

The exercise comparison checks all 82 native/Wasm outcomes, source locations, and stopping phases.
The default artifact is 3,209,569 bytes. The enabled artifact is 3,212,138 bytes.
Both artifacts require only `host.interrupt_requested`.
The editor and terminal artifact copies contain the final default build.
See [the reference report](tasks/CONTENT_REFERENCE.md) for source citations and observed behavior.

The JVM helper uses `extend Content;` to expose fixture declarations.
The Rust and Wasm fixture adapters replace that line with `import Content;`.
They also import Content directly in the test session.
This adaptation does not establish general module-extension support.
The original Salix source fixture requires no source changes.

Repeat the selected checks:

```sh
python3 experiments/content-runtime/run-reference.py
python3 experiments/content-runtime/run-counter.py
cargo test --locked --all-features --test content --test content_runtime
npm run build --prefix betterrascal
./scripts/build-repl.sh
node betterrascal/tests/wasm.cjs
node scripts/repl-wasm-smoke.cjs
node betterrascal/tests/browser.cjs
```

## Explicit limits and next step

`serve` and `shutdown` have assignable function types.
Calling either function reports `UnsupportedOperation`. No server backend exists.
Full native callable reification remains unsupported.
When another imported library also exports `head` or `delete`, calls retain the existing argument-based dispatch.
Function-value type metadata remains unavailable for those ambiguous unqualified names.
Qualified Content constructor names fail with `UndeclaredVariable`, as in the selected JVM checks.
Use unqualified constructor names after importing Content.
Full Content reification remains unsupported because the reifier does not encode overloaded constructors.
Request and Response reification retains the existing common-keyword metadata limit.
General user constructor overloading is not part of this increment.

The reference permits updates to the shared `Content::mimeTypes` global.
The current native facade does not implement mutable state shared between importing modules.
Updates to that native table report `UnsupportedOperation`.
Reading the table or changing an independent map copy remains supported.
A shared native library scope needs a separate design before this limitation can be removed.
The reference suite records the successful JVM mutation case separately from its unsupported runtime outcome.
Qualified assignment remains outside the current command syntax.

The default-off `browser-content` feature retains its [static display contract](CONTENT.md).
Dynamic Content does not start an application or emit a browser handle.
Files and JSON payloads do not acquire new display behavior.
Scripts remain disabled in the static HTML iframe.

The subsequent D18 increment implements the confirmed browser host for Counter.
It includes callback retention, invocation, serialization, disposal, reload behavior, and DOM isolation.
See [the browser boundary](BROWSER_ADAPTER.md).
OPFS remains on the approved backlog.

## Changed files and interfaces

The runtime changes are in `src/session/content.rs`, `modules.rs`, `functions.rs`, `declarations.rs`, and the selected library helpers.
`src/fields.rs` adds native constructor variants selected by arity.
Other Datatype initializers supply the new metadata fields.
`src/value.rs` supplies the selected server function types.
`src/session/exceptions.rs` supplies the two selected structured runtime exceptions.
`src/session.rs` connects Content imports and field errors to the existing evaluator.

The regression tests are in `tests/content.rs`, `tests/content_runtime.rs`, and the shared Wasm helper.
The browser tests exercise local callback values through the existing REPL interface.
Reference cases and copied sources are in `experiments/content-runtime/`.
Documentation records the completed dependency target and the remaining host boundary.

There is no change to the public evaluation request or response format.
There is no new Wasm import or export.
The selected server function types are new interpreter-visible declarations.
Calling them remains explicitly unsupported.
