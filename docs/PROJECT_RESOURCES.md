# Project resources from a server

Status: confirmed and implemented. Native Rust, Wasm, and actual Chromium checks pass.
The user questioned eager resource snapshots and requested a route similar to module loading.
This proposal replaces the earlier preload-manifest proposal. That proposal was not approved or implemented.
It does not implement the deferred OPFS backend.

## Measured requirement

The 33-module SpaceTime source group loads in native Rust and Wasm.
Application construction then calls:

```rascal
parse(#start[Form], |project://spacetime/src/main/rascal/spacetime/demo/ql/tax.myql|)
```

The user removed saved-image persistence from the prepared browser example.
Its view no longer reads an image directory. The first IO increment needs only file reads.

## Resource mapping

Keep the original Rascal `project` scheme. Map a configured project name to an HTTP directory:

```js
projectRoots: {
  spacetime: './projects/spacetime/',
}
```

Resolve relative roots against the launcher URL, including its deployment subdirectory.
A root beginning with `/` is relative to the current origin. A root beginning with `./` is relative to the launcher directory.
Neither form embeds the server hostname or port in Rascal code.
The same launcher configuration can run on localhost and on a production domain.
Pass resolved absolute root URLs to the worker so its script directory cannot change their meaning.
For example:

```text
project://spacetime/src/main/rascal/spacetime/demo/ql/tax.myql
    -> https://example.org/projects/spacetime/src/main/rascal/spacetime/demo/ql/tax.myql
```

Fetch a file when Rascal reads it. Do not download every project resource at startup.
Keep module source discovery and resource access as separate operations.
Both operations can use the same deployed project tree and URL validation rules.
The original application source requires no resource URI adaptation.
An unconfigured project has no resolver.

## Execution boundary

The module loader can repeat pure dependency preparation before execution.
A resource path can depend on runtime values and can first occur after assignments or output.
Do not repeat evaluation to discover or fetch that path.

Use a synchronous host IO call from Wasm, with asynchronous HTTP work in a separate IO worker:

1. The interpreter reaches a resource operation and calls its host resolver.
2. The JavaScript host sends the operation to the IO worker.
3. The interpreter worker waits on a bounded shared-memory response channel.
4. The IO worker fetches the file and publishes the result.
5. The host resolver returns the bytes or error to the same evaluation stack.
   Execution continues after that single IO call.

The page remains responsive because only the interpreter worker waits.
The application already requires cross-origin isolation and shared memory for interruption.
The extra IO worker can service the request while the interpreter worker's event loop is blocked.
A fetch awaited on that blocked event loop would not work.
Use bounded chunks for response bytes rather than a single unbounded shared allocation.

Interrupt must abort the fetch and wake the waiting worker. A late response must not reach another request.
Keep one interpreter operation active at a time, including while it waits for IO.
A canceled read preserves session context under the existing interruption rules.
Use a synchronous resource provider for native tests with the same result and error contract.
This adds a host import and an IO worker. It does not require a resumable evaluator or Asyncify.

## Deferred directory operations

The user requested removal of saved-image persistence from the browser example.
Remove its controls, messages, update cases, model fields, Image datatype,
image-directory arguments, and file-listing helpers from the prepared sources.
Keep the sibling reference project unchanged.

Directory listing, file metadata, and directory index generation are outside this first IO increment.
Do not implement empty listings or synthetic metadata as substitutes.
A later resource increment can select the directory interface when an application requires it.
Saved-image persistence needs a separate Wasm design. OPFS remains approved future work.

No resource result cache is selected for this first increment.
Do not reuse the module loader's session source cache for file contents.
File-read freshness must be explicit in the implementation contract.

## Initial scope

- Location input for `ParseTree.parse` and selected `readFile` signatures.
- Configured read-only project roots and file bytes.
- Matching native and browser resolver results, errors, and parse-tree source URIs.
- The same shared worker client and host interface for BetterRascal and standalone pages.

Reject invalid paths, traversal outside a configured root, unsupported signatures,
unsupported resource operations, and excessive resource sizes explicitly.
Keep fetch failures distinct from missing resources and interruption.
Resolve HTTP URLs under the configured project root. Keep the logical project URI in Rascal values and tree locations.

OPFS, writes, binary image save/load, direct access to other URI schemes, and trusted widget assets remain separate work.
Module reload does not change resource root configuration. A new runtime can use new roots.
Do not replace an unavailable file with empty input or an empty directory.

## Checks before integration

First run an independent browser capability probe for the blocking host bridge.
Check delayed fetch, chunk transfer, HTTP failure, interruption, and a late response.
This probe must not change the production interpreter or its module-loading protocol.

Then test the implemented interface:

- A dynamically computed file path loads only the requested file.
- Statements before and after a read execute once. No evaluation is replayed.
- A delayed fetch leaves the page responsive and can be interrupted without discarding the REPL context.
- Native and Wasm agree on successful reads, exceptions, and parse-tree source locations.
- SpaceTime construction and initial Content replies are compared with the pinned JVM.
  Continue from the next actual failure. Construction alone does not establish event support.

## Capability result

The independent [browser probe](../experiments/project-resources/README.md) passes nine Chromium checks.
Coordinator verification repeats those nine checks successfully.
It verifies on-demand reads, exact multi-chunk transfer, page responsiveness,
statement markers without replay, HTTP and network errors, cancellation during headers and body,
and isolation from late replies. Browser and server cleanup pass.
That first probe is a synchronous JavaScript simulation. The production checks below use actual Rust/Wasm.
Other browsers and the full 30-second deadline path remain untested.

## Implemented interface

The host import is `host.read_resource(uriPtr, uriLength) -> i32`.
The host reads the logical URI from Wasm memory. It writes bytes through the separate
`resource_result_resize(length) -> pointer` export. A zero pointer rejects an excessive size.
Reacquire memory views after resizing. The normal request/output buffer is not used by this call.
The paused evaluation already holds that buffer's session borrow.

| Status | Meaning | Result buffer |
| --- | --- | --- |
| 0 | Successful read | File bytes |
| 1 | Missing file | Not required |
| 2 | IO failure | UTF-8 message |
| 3 | Unsupported operation | UTF-8 message |
| 4 | Interrupted | Not required |
| 5 | Resource limit | UTF-8 message |

All Wasm hosts must supply the new import. No old-host compatibility path is retained.
The shared browser client supplies the production implementation.
The simple terminal without configured project roots rejects resource reads explicitly.

`RascalRuntime` and `launchSalix` accept `projectRoots` as shown above.
The main page owns the IO worker. It can cancel that worker's fetch directly while the
interpreter worker waits. Each read has a separate 64 KiB shared payload and a request ID.
A read has an 8 MiB byte limit and a 30-second deadline. HTTP redirects are rejected.
The IO worker uses `fetch` with `cache: 'no-store'`. It does not cache file contents.
Failed, canceled, oversized, and disposed operations discard partial bytes.

Native hosts use `Session::set_resource_reader` with the public `ResourceReader` trait.
`ResourceRequest` supplies the logical URI, project name, and decoded path segments.
`ResourceError` distinguishes missing files, IO, unsupported operations, interruption, and limits.
`ProjectFileReader` supplies a native filesystem provider with canonical project roots.
It rejects paths that resolve outside those roots. The session checks the returned byte limit too.
Reset clears Rascal bindings and preserves the host provider configuration.
A new browser runtime supplies fresh root configuration and workers.

## Run a native Rascal project

Build `rascal` with `cargo build --locked --release --bin rascal`. On Arch Linux,
run `makepkg -si` in `packaging/arch` to build the package from this checkout
and install it with Pacman. Run the project command from the project root.

```sh
rascal run my::Tool -- arg1 arg2
rascal run my::Tool --function part1
```

- `Source` in `META-INF/RASCAL.MF` gives the source directories in search order.
  Separate multiple directories with commas. The default is `src`.
  Without a manifest, the launcher uses `src/main/rascal` if it exists.
- `Main-Module` selects the entry module. Use a positional module name or
  `--module` to set or override it.
  `Main-Function` selects the function and defaults to `main`. Use `--function`
  to override it. The launcher passes all arguments after `--` as one `list[str]`.
  If you supply no arguments and the function has a zero-parameter alternative,
  the launcher calls that alternative.
  An integer result gives the process exit status. Other results go to standard output.
- `Project-Name` sets the authority of `project://` URIs for the project root.
  When absent, the launcher uses the top-level `artifactId` from `pom.xml` or
  the name of the project directory.
- Use `--source DIR` once for each external Rascal source directory. Use paths
  relative to the project root or absolute paths. The runtime supplies the bundled
  standard library. The launcher does not resolve Maven dependencies or run Java.

The launcher gives Rascal code access to local files with the permissions of
the current process. Use it with trusted code.
[Launcher decision](DECISIONS.md#d55-native-project-launcher)

### Open the native REPL

Run `rascal` to open a session. Enter Rascal commands with their usual
terminators. If the parser needs more input, the prompt changes to `>`.
Use the arrow keys to recall commands from this session. Press Ctrl-C to
discard the current input or interrupt an evaluation. Enter `:quit` or
press Ctrl-D at an empty prompt to exit.

Start the REPL from the project root to import local modules. Use
`rascal repl --source DIR` to add another source directory.

### Run a single file

```sh
rascal MyFile.rsc arg1 arg2
```

Give the file a `module` declaration and a `main(list[str] args)` or `main()` function.
The launcher passes all arguments after the filename to `main`.
The file can import bundled library modules. Use project mode to load
other local modules. The current directory stays the same during execution.

## Native file access

On native Rust, call `Session::set_native_file_access(true)` to use
`file:///` and `cwd:///` URIs. The session uses the process's OS permissions. Enable
this option only for trusted Rascal modules. The option persists through
session reset. The browser has separate resource providers.

The native backend supports text and byte reads and writes, appends,
`listEntries`, `.ls`, directory creation and removal, file and directory
checks, `touch`, and timestamps. File reads also work through ParseTree,
ValueIO, and JSON. Reads use the shared 8 MiB resource limit. Locations
use no authority, query, or fragment. A `file:///` path is absolute.
A `cwd:///` path starts at the process working directory.
[Native file decision](DECISIONS.md#d54-native-file-access)

For the native performance probe, supply a workspace JSON file:

```json
{
  "nativeFiles": true,
  "active": "workspace:///Main.rsc",
  "modules": [
    {
      "source": "workspace:///Main.rsc",
      "code": "module Main\nimport IO;\nstr digest(loc input) = md5HashFile(input);"
    }
  ]
}
```

```sh
cargo build --locked --release --example performance_probe
target/release/examples/performance_probe workspace.json 'digest(|file:///path/to/input.txt|);'
```

Add the project modules and their local dependencies to `modules`.
The probe reports `sessionMs` and `evaluateMs`. The latter includes
module loading and the command. For a JVM comparison, use the same
source, input path, and operation. Compare cold runs separately from
measurements that reuse a session.

## Supported Rascal operations

`import IO; readFile(loc)` supports UTF-8 text, a matching UTF-8 BOM, and the selected
`charset` and `inferCharset` keyword forms. Explicit decoding supports UTF-8 only.
When inference is enabled, the charset option is ignored, as in the reference.
Inference of non-UTF-8 input remains unsupported. Malformed UTF-8 uses Java's replacement rule,
including encoded surrogate sequences. CR, LF, and CRLF are preserved.

A location region selects decoded Unicode codepoints. Reads beyond EOF return available text.
`parse(#S, loc)` and `parser(#S)(loc, loc)` parse those selected characters.
Tree and parse-error locations retain the logical project URI and start at offset zero within the region.
The reference rejects different input and origin locations for a location-based parser; this runtime does too.
String-input parsing retains its separate origin form.

Missing `readFile` inputs throw `PathNotFound(loc)`. Missing parser inputs throw `IO(str)`.
Grammar parse failures throw catchable `ParseError(loc)` with the input source position.
Diagnostic messages for host IO are host-specific. Their call-site spans differ from the JVM's
standard-library declaration spans. The comparison checks exception payloads and parser input locations.
Resource reads support configured project files, session memory files, and bundled standard-library source.
Bundled reads use the `stdlib:///path/Module.rsc` location produced by the module loader.
The reader applies the same UTF-8 and source range rules to the bundled text.

## Production verification

- The pinned JVM study passes 28 cases. Native and Wasm match 25 selected cases.
  Three cases are explicit unsupported results: non-UTF-8 inference and two other-scheme reads.
  See [the reference study](tasks/RESOURCE_READ_REFERENCE.md).
- Five native resource tests pass with default features and all features.
  They cover byte limits, unsafe paths, regions, error payloads, interruption, reset, and retained effects.
- All 524 native tests pass in 65 suites, including doc-tests.
- The [actual runtime browser test](../experiments/project-resources/runtime.cjs) passes 23 checks.
  It covers relative roots, no preload, fresh reads, large transfers, errors, interruption,
  page responsiveness, Content callback reads, worker failure, and disposal.
- BetterRascal passes its browser suite with an installed project root and a REPL file read.
- The [SpaceTime browser check](../experiments/spacetime-ql/resource-browser.cjs) fetches only `tax.myql`
  over HTTP and constructs Content. Native and Wasm construct the same value.
  The boot callback now passes the [selected dispatch and subtype checks](IMPORTED_DISPATCH.md).
  The [stack increment](EVALUATOR_STACK.md) now permits the selected boot and initialization requests.
  This is not a working SpaceTime page yet.

The source-loading preparation protocol is unchanged. No evaluation is replayed to fetch a file.
Strict Clippy still reports existing lints in `command.rs` and `grammar_values.rs`.
Clippy passes with those three lint categories allowed; no allowances were added to source files.

## Source-discovery correction

The combined SpaceTime HTTP check exposed repeated preparation after each single missing source.
Preparation now collects every missing module that it can discover from the currently available sources.
Shared missing names are returned once. A native check confirms no initializer runs during this pass.
The existing module-loading browser study still passes its diamond, error, later-grammar, and interruption checks.
No AST cache, new parser, or evaluation replay was added.

The full SpaceTime HTTP check now fetches 25 external modules and only tax.myql, then reaches the recorded boot blocker.
Its observed cold duration was about 68 seconds. Before this correction it exceeded the 180-second test limit.
These are bounded test observations, not a controlled performance benchmark. Cold startup remains slow.
