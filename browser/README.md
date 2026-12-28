# Reusable Content adapter

These ordinary ES modules have no IDE dependency. Use `dist/runtime/`, built with `python3 scripts/package.py`.
Import the public exports from `index.js`. Optional packs supply their own asset directories.
Serve the parent page with `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`.
The Wasm file must export `memory`, `repl_input_resize`, `repl_output_ptr`, `repl_evaluate`, `content_request`, and `resource_result_resize`.
It must export `content_request` also when interactive Content is disabled.
The worker requires `module_prepare` only if the page gives `entryModule` or `moduleRoots`.
It requires `module_load_prepared` only if the page gives `preparedModules`.
If a necessary export is missing, `ready` rejects with the name of the export.

`runtime-client.js` exports `RascalRuntime`.

```js
const runtime = new RascalRuntime({ wasmURL });
const capabilities = await runtime.ready;
const result = await runtime.evaluate({
  source: 'repl:///example', code: 'counterWebApp()', workspace,
  captureContent: true,
});
```

The optional `workerURL` selects another module worker URL.
The default URL points to `runtime-worker.js` beside the client.
`wasmURL` resolves against the parent page URL. The worker receives the absolute URL.
`ready` resolves to `{interactiveContent: boolean}`. `capabilities` contains that value after initialization.
`busy` is true while a request is active or queued.
`onBusyChange(boolean)` and `onFatal(Error)` are optional callback properties.
The client also emits `busychange`, `dispose`, and `fatal` events through `EventTarget`.
The host uses these events without replacing the caller's callbacks.
A fatal stop, such as a Wasm trap, terminates the worker. The client then emits `fatal` with the Error as `event.error`, and calls `onFatal`.
Pending requests reject with the same Error. A fatal stop does not emit `dispose`.

`evaluate` preserves the native evaluation result, including diagnostics and optional preview metadata.
`content(request)` preserves the Content protocol result, including callback output and diagnostics.
Both methods use the same serial queue.
`interrupt()` sets the cooperative interrupt flag for the active operation.
`disposePreview(handle)` cancels matching queued requests and revokes the handle locally.
It interrupts only a matching active callback. It then queues one backend disposal operation.
Repeated disposal of the same handle returns the same promise.
Canceled requests reject with an Error whose `kind` is `ExpiredPreview`.
`dispose()` terminates the worker and rejects pending requests.
Use a new runtime for Reset.

`content-host.js` exports `mountContent` and `launchSalix`.

```js
const controller = await mountContent({ runtime, preview: result.preview, target, onError, onEventError,
  assetRoots: { '/salix/': './libraries/salix/assets/salix/' } });
controller.freeze('The module is invalid.');
controller.resume();
await controller.close();
```

The target must have a defined height. The host adds only an iframe with full target dimensions.
Fragment-only links such as `href="#"` stay in the application document, as in a Salix page that the JVM serves.
The frame base points to the host page, so the frame bootstrap prevents their navigation after element handlers run.
The caller supplies preview controls and error display.
`freeze` blocks events without disposing the attachment. `resume` enables events again.
`close` removes the frame and returns the backend disposal promise.
An error of the callback in an event does not stop the application. The host drops the event and continues.
`onEventError` receives the Error, and `null` after the next event without an error.
A Salix application keeps its last model and view, because Salix stores them after a complete event.
An error at the start, an interruption, a resource limit, and a validation failure revoke the attachment
and preserve its frozen frame.
`closed` is then true. `close` can still remove that frame.
`onError` receives the Error that stopped the application. Native diagnostics remain available as `error.diagnostic`.
A native `PreviewPaused` diagnostic freezes the frame until the caller resumes it.
A call of `dispose()` on the runtime removes the frame. A fatal stop of the runtime preserves the frozen frame and calls `onError`.
Runtime busy events pause callback dispatch.
The interpreter revokes the attachment when a module replacement commits.
The caller applies D18 frame replacement and pause rules from the evaluation result.
The client does not inspect workspace sources to select a replacement policy.

For a standalone page, call:

```js
import { launchSalix } from './content-host.js';

const workspace = await fetch('./modules.json').then(response => response.json());
const application = await launchSalix({
  target, wasmURL: './rascal_wasm_interpreter.wasm', workspace,
  expression: 'counterWebApp()',
});
// application contains runtime, preview, controller, and close().
```

### Compiled application

A compiled Wasm file contains one application (D71). Use it in place of the interpreter file:

```js
const application = await launchSalix({
  target, wasmURL: './application.wasm', expression: 'counterWebApp()',
});
```

Do not give `workspace`, `entryModule`, `moduleRoots`, or `preparedModules`. The compiled file has no module loader.
`expression` must be the compiled expression. The file rejects a different expression.
Project files and assets stay separate files. Use `projectRoots` and `assetRoots` as with the interpreter.

### Workspace and errors

`workspace` uses the native `{active, modules}` shape. Each module record contains `source` and `code`.
The launcher rejects a disabled interactive feature before evaluation.
Its `close` method closes the preview and terminates the owned runtime.
A callback failure, a validation failure, or a Wasm trap shows an error above the frozen standalone frame.
The packaging task supplies the HTML page, module sources, and Wasm artifact.

The frame executes the complete application document, including its head, CSS, scripts, and inline event handlers.
The build copies the pinned original `salix.js` with its license. The original client applies patches and manages events, commands, subscriptions, and alien widgets.
Rascal language and library support can still limit an application.
The iframe uses `sandbox="allow-scripts allow-downloads"` and an opaque origin (D46). It has no direct access to the IDE document.
Static `browser-content` output keeps its separate script-disabled policy.

`mountContent` and `launchSalix` accept `assetBaseURL` and `assetRoots`:

```js
assetBaseURL: document.baseURI,
assetRoots: {
  '/spacetime/': './assets/spacetime/',
  'https://cdn.example/widgets/': './assets/widgets/',
},
```

The default base is the launcher URL. A document can supply its own HTTP(S) base.
Asset mappings use directory prefixes. Select `/salix/` explicitly from the optional Salix pack. There is no default asset mapping.
The loader maps initial `src` attributes and stylesheet links. The frame also maps ordinary `fetch` asset requests.
Nested JavaScript imports, CSS URLs, and dynamically inserted elements follow normal browser URL rules.
Supply a matching server path when those resources use absolute paths.
Opaque frames require suitable CORS and resource headers. The example server supplies these headers.
Application CSP and browser API restrictions still apply.

The frame sends GET fetches under `/<applicationId>/` through a private MessageChannel.
The host invokes the retained Content callback in the Wasm worker. Other fetches use the browser.
Callback responses preserve status, headers, and body. Duplicate query keys are rejected. Callback POST requests return 405.
Callbacks run in sequence. Runtime busy events pause dispatch.
A native diagnostic stops the attachment and freezes its frame. The host does not invent an HTTP response for that diagnostic.
A genuine non-success Content response reaches the application client unchanged.

Run the transport checks with `node browser/runtime-client-checks.cjs`.
Run the checks of the necessary exports and of a Wasm trap with `node tests/compiled-host.cjs`. They use small Wasm stubs.
Run the document, script, CSS, and fetch checks with `node experiments/application-document/browser.cjs`.
Run the actual worker transport and resource checks with `node experiments/project-resources/runtime.cjs`.
These checks use the existing BetterRascal Playwright dependency and `/usr/bin/chromium`.
Set `CHROMIUM_PATH` to select another Chromium executable.
The [D22 report](../docs/SPACETIME_FRAME.md) records the current application checks.

## Read project files

Pass relative project roots to `RascalRuntime` or `launchSalix`:

```js
projectRoots: {spacetime: './projects/spacetime/'}
```

The launcher resolves the roots against its page URL. A resource such as
`project://spacetime/src/main/rascal/spacetime/demo/ql/tax.myql` loads on demand under that root.
Rascal source contains no deployment hostname or port.
The main page owns a separate IO worker. The interpreter waits on shared memory and continues
on the same stack. Interrupt aborts the fetch and preserves session context.
Reads have an 8 MiB limit and a 30-second deadline. File contents are not cached.

Copy `resource-host.js`, `resource-io.js`, and `resource-protocol.js` with the other runtime files.
The build scripts include them. Every Wasm host must now supply `host.read_resource`;
the worker implements it through `resource_result_resize` and a separate result buffer.
Directory operations, writes, and OPFS are not implemented.
See [D21](../docs/PROJECT_RESOURCES.md) for supported text encodings, errors, and checks.

Every current Wasm host must also supply `host.random_bytes() -> i64` for UUID generation.
The JavaScript function returns a `BigInt` with eight random bytes:

```js
random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0]
```

Rust uses two calls for each version-4 UUID. Native Rust uses operating-system randomness.
The runtime also requires two clock imports. Both return a JavaScript Number in milliseconds:

```js
wall_time_ms: () => Date.now(),
monotonic_time_ms: () => performance.now()
```

`realTime()` and `getMilliTime()` return Unix milliseconds.
`getNanoTime()` converts monotonic milliseconds to integer nanoseconds.
This conversion does not increase the host clock precision.
CPU clocks remain unsupported in Wasm.
Supply all five host imports when loading the current runtime, including `host.interrupt_requested` and `host.read_resource`.
Rebuild and distribute the worker with its matching Wasm artifact.

Application document scripts and stylesheets use anonymous CORS unless they specify a `crossorigin` attribute.
This permits opaque Salix frames to load assets under COEP require-corp on GitHub Pages.
Asset hosts must supply suitable CORS response headers.

## Loading animation

Include `logo-loader.css` in the document head. Put the contents of `logo-loader.html`
inside the launch target before the startup script. `launchSalix` controls that overlay.
It removes the overlay after the application frame becomes ready or startup fails.
Targets without this markup do not show an overlay.

For another startup path, import `startLoader` from `index.js`.
Call `const finish = startLoader(element)` when startup begins. Call `await finish()`
when startup ends. Repeated finish calls return the same promise.
Set `--logo-loader-bg` to the application background color.
For a panel, use `position: relative` on the panel and `position: absolute` on its overlay.
Reduced-motion mode skips animation. An overlay in a hidden panel finishes immediately.
The controller preserves the supplied SVG structure.
