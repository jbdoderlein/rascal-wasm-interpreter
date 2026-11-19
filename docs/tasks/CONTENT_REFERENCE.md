# Content JVM reference cases

Scope: D10 interpreter-side extension, confirmed on 2026-11-16.
The cases define reference behavior for the coordinator's runtime and metadata work.
They do not change the runtime or browser host.

Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The reference worktree is clean.
The environment files record Java versions and source hashes.

## Execute

Use the existing pinned Java build and dependency classpath from `experiments/reference/build/classpath.txt`.
The runner does not build or change the reference submodule.

```sh
python3 experiments/content-runtime/run-reference.py --record
python3 experiments/content-runtime/run-reference.py
```

The runner compiles the current `ReferenceProbe.java` into a temporary directory under this experiment.
It does not use the cached probe classes.
Both Java probes check the evaluator's class origin.
Both probes reset the evaluator before each case with `freshSession: true`.
The diagnostic run executes every command, including imports and state changes.
The runner rejects module errors that the reference prints without throwing an exception.

Cases execute in array order.
Import `ContentRuntimeFixture` and `Content` before the expressions.
The final import sequence starts a fresh session.
The final callback must return `"1:/"`, after an earlier callback observes module state `7`.
This checks session isolation in both runs.
Other case inputs use local closures or the fixture.
No external files or services supply test data.

## Coverage and observed behavior

The suite contains 110 commands: four imports and 106 focused cases.
It contains 13 expected errors.
The diagnostic snapshot records error classes, exception values, messages, and source locations.
No expected result contains a callback or function display string.
Map comparisons use Rascal equality or selected entries.

| Area | Cases and observations |
| --- | --- |
| Requests | `get`, `delete`, and `head` expose `path`. All five variants support empty `headers`, `parameters`, and `uploads` defaults and explicit keyword values. |
| Body | `Body` accepts a `value(type[value])` closure. `post` and `put` expose it through `.content`. Calls through that field return the supplied value. |
| Content variants | Static Content exposes `.response`. Dynamic Content exposes `.id` and `.callback`. Both variants support `title` and `viewColumn`. |
| Defaults | Static title is `"*static content*"`. Dynamic title defaults to the current `id`. An `id` update changes an unset default title. Both view defaults are `1`. |
| Updates | Request fields, Content keyword fields, and dynamic callbacks accept updates. |
| Callbacks | `.callback(request)` returns a Response. Calls observe changed module state and changed local state. A replacement callback supplies its own result. |
| Response wrappers | String responses use HTML. Status explanations and `plain` use plain text. Selected overloads accept `header=`. |
| Files | Constructors preserve file locations. The location helper selects MIME types by extension. Unknown extensions use `text/plain`. No file is read. |
| JSON values | Cases check status, header, payload, date format, and all five Boolean defaults. Custom keywords and custom formatter calls are checked. |
| Default response | `response(value)` creates a JSON response. Tests compare structural fields. The formatter overload preserves callable behavior. |
| ViewColumn | The alias is `int`. Helpers return `-1`, `-2`, and valid normal columns. `0`, `10`, `-1`, and a string cause `CallFailed`. Direct keyword storage accepts `99`. |
| Patterns | Constructor patterns match static and dynamic Content, Requests, and Response variants. Bound callbacks and Body values remain callable. |
| Missing fields | The selected absent variant fields throw `NoSuchField`, through the Java `Throw` class. They do not return default values. |
| Qualified constructor names | `Content::head` and `Content::get("/")` report `UndeclaredVariable`. Unqualified names work after import. |
| Callable values | Typed bindings accept selected Request constructors, Response helpers, Content helpers, Status constructors, and view-column helpers. |
| MIME mutation | The JVM helper reads updates to the shared native table. The current port rejects table mutation explicitly. Independent map copies remain mutable. |
| Native signatures | Typed bindings accept `serve` as `void(loc, Response(Request))` and `shutdown` as `void(loc)`. Neither function is called. |

The displayed JSON date format escapes apostrophes. These escapes belong to Rascal string display.
A separate equality case checks the raw string value.

## Source evidence and host boundary

- [Content declarations](../../rascal/src/org/rascalmpl/library/Content.rsc:37) define both Content variants and their defaults.
- [Body and Request](../../rascal/src/org/rascalmpl/library/Content.rsc:54) define the alias, constructor fields, and common keywords.
- [Response declarations and helpers](../../rascal/src/org/rascalmpl/library/Content.rsc:81) define response variants and overload dispatch.
- [ViewColumn declarations](../../rascal/src/org/rascalmpl/library/Content.rsc:176) define the alias and guarded helpers.
- [Webserver declarations](../../rascal/src/org/rascalmpl/library/util/Webserver.rsc:5) define the native interface signatures.

The Content constructors, aliases, field operations, patterns, and Rascal callback calls can operate independently of host IO.
The same applies to `html`, `plainText`, `plain`, and the selected `response` wrappers.
`file` and `response(loc)` construct values and select MIME data without file IO.
`jsonResponse` and the value wrappers construct values without JSON transport or serialization.
The formatter tests call explicit Rascal functions directly.

`serve(loc, Response(Request), bool asDaemon=true)` and `shutdown(loc)` require a server host for execution.
Their signatures can exist independently of that host.
The signature case establishes assignability without execution.
It does not establish server behavior or keyword invocation behavior.

Unsupported by this experiment: HTTP transport, file streaming, JSON serialization, browser effects, and Java server execution.
These operations remain outside the authorized task.
Rust and Wasm match 109 selected outcomes. Native MIME-table mutation is explicitly unsupported.
That case succeeds in the JVM and records `nativeError: UnsupportedOperation`.

## Checks and unresolved issues

Recorded all 110 outcomes with the pinned JVM.
Then verified all 110 outcomes and all 13 exact diagnostics without recording.
Both fresh-session sequences passed.
All expected Boolean observations are `true`.
No unresolved case remains in the final suite.

An exploratory literal empty-map pattern caused the reference's internal `ImplementationError`: `Map in pattern not yet implemented`.
The final constructor pattern binds a typed map and compares it with `()`.
That case checks supported matching without approximating the failed reference pattern.
The internal error is not an expected runtime requirement.
An exploratory qualified MIME-table assignment caused `RascalStackOverflowError` in the pinned JVM.
It is not an executable coverage case. The supported mutation observation uses the unqualified global.

## Changed files and interface

All created files are inside the permitted paths:

- `experiments/content-runtime/cases.json`
- `experiments/content-runtime/run-reference.py`
- `experiments/content-runtime/modules/ContentRuntimeFixture.rsc`
- `experiments/content-runtime/reference-results.json`
- `experiments/content-runtime/reference-diagnostics.json`
- `experiments/content-runtime/reference-environment.json`
- `experiments/content-runtime/reference-record-environment.json`
- `experiments/content-runtime/record.log`
- `experiments/content-runtime/record-probe.log`
- `experiments/content-runtime/verify.log`
- `experiments/content-runtime/verify-probe.log`
- `docs/tasks/CONTENT_REFERENCE.md`

The case schema follows the existing reference runner: `name`, `command`, `category`, optional `freshSession`, and `expected` or `expectedError`.
The fixture exports test helpers and mutable test state.
There is no runtime, browser, or metadata interface change.
