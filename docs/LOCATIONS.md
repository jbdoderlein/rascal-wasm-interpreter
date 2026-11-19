# Location values and browser filesystem preparation

Status: implemented under D15, confirmed on 2026-11-15.

## Required behavior

A Rascal `loc` contains a URI and optional source-region information.
The region has an offset and length. It can also have begin and end line/column pairs.
The URI identifies a resource. Constructing the value does not access that resource.

The pinned JVM establishes these rules:

- URI fields return decoded text. Display encodes spaces and non-ASCII characters.
- Scheme and host spelling normalize case. The authority preserves the user information's case.
- Repeated path separators collapse. Dot segments remain present.
- Percent-encoded slashes and literal slashes produce equal locations after decoding.
- An empty query or fragment compares equal to its absent form.
- URI-only locations, offset/length locations, and complete regions are distinct values.
- `.top` removes the region. URI field updates preserve the region.
- `.offset?` and `.begin?` inspect available information.
- Missing information produces `UnavailableInformation`. Unknown fields produce `UndeclaredField`.
- `loc has field` is unsupported in the pinned runtime.
- Region calls use signed 32-bit integer conversion. Negative values produce `IllegalArgument`.
- Reversed line order and reversed columns on one line produce `IllegalArgument`.
- `.begin` and `.end` expose `line` and `column` tuple labels.
- Ordering follows URI comparison and the reference region-containment rule. It ignores line/column data.

The reference has asymmetric error handling for integer overflow.
An offset above 2147483647 produces `NumberFormatException`.
Overflow in a line/column tuple produces `IllegalArgument`.
Field-update overflow produces `ArithmeticException` through vallang's checked integer conversion.
The recorded diagnostics retain these differences, exception values, and source positions.

Host, user, and port fields depend on the reference scheme registry.
Filesystem listing, resource existence, and URI resolution need a separate host interface.
This study does not select one.

## Confirmed representation

Add `Type::Loc` and an owned location value in the existing `Value` enum.
Use a small Rust record with normalized decoded URI parts:

```text
SourceLocationValue
  uri: UriParts
    scheme: String
    authority: Option<String>
    path: Option<String>
    query: Option<String>
    fragment: Option<String>
  region: Option<Region>
    offset: i32
    length: i32
    lines: Option<LineRange>
      begin: LineColumn
      end: LineColumn
```

All components belong to the value. Updates return a new value.
Local Rust helpers validate the selected URI syntax, normalize components, and encode display text.
The initial increment uses no additional URI crate.
Preserve the pinned behavior through the reference suite. Reject unsupported forms explicitly.
Do not substitute browser URL normalization, which can remove dot segments.

The existing diagnostic `Location` record remains separate.
That record always contains a source span and cannot represent URI-only values.
The existing parser engine, typed evaluator, scope store, collector, and browser protocol remain in use.
The value requires no URI interning table, browser object, resolver registry, or additional memory owner.

## Implemented scope

- `loc` types, reification, typed bindings, arguments, and typed patterns.
- Location literals with expression interpolation through the shared parser.
- URI-only values, offset/length regions, and complete source regions.
- Equality, collection keys, ordering, URI fields, and immutable field updates.
- Pure file-name, parent, extension, and child-path operations.
- Selected HTTP and HTTPS host, user, and port reads.
- The inert `examples` documentation tag, used by `vis::Text`.

Location literal patterns produce `UnsupportedPattern`, as in the pinned interpreter.
Typed patterns such as `loc x := value` are supported.
Field assignment first reads the old field. A missing offset therefore fails assignment.
The immutable update form can add offset/length data.

The unchanged Diff probe now stops at a missing ParseTree source in `vis::Text`.
The unchanged App probe passes its location signature and stops at its try statement.
Regex patterns and Webserver dependencies remain additional App requirements.
The [blocker observations](../experiments/locations/blockers.json) retain both diagnostics.

Other host schemes, host-field updates, query-parameter maps, and directory IO remain explicitly unsupported.
IPv6 zone identifiers and URI escapes with invalid UTF-8 remain explicitly unsupported.
JSON location flags and a complete Location library are separate increments.
Passing a location case does not establish complete Salix support.

## Executed reference checks

The cases are in [the location experiment](../experiments/locations/cases.json).
All 123 selected JVM observations pass. The separate diagnostic check matches 32 recorded errors.
The main observations retain values and error classes.
The supplemental observations retain exact exception values and source positions.
Unordered collections are checked through Rascal equality or lookup, rather than display order.
Native and Wasm acceptance checks pass for the selected implementation scope.
The three source observations use a workspace fixture in native and Wasm tests.
The JVM loads that same fixture through an import.

Run:

```sh
python3 experiments/locations/run-reference.py
```

The command requires the existing pinned JVM build and classpath.
Use `--record` only when intentionally updating the reference observations.

## Reference sources

Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The reference classpath uses vallang 1.1.1.

- [Location literal evaluation](../rascal/src/org/rascalmpl/semantics/dynamic/LocationLiteral.java).
- [Location calls, fields, updates, and ordering](../rascal/src/org/rascalmpl/interpreter/result/SourceLocationResult.java).
- [URI helpers](../rascal/src/org/rascalmpl/uri/URIUtil.java).
- [Source grammar](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc).
- [Upstream location tests](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Locations.rsc).
- `vallang-1.1.1.jar`: `SourceLocationURIValues` and `SourceLocationValues`, inspected with `javap`.

The reference URI value normalizes decoded components before storing them.
Its specialized Java subclasses are storage optimizations. The Rust record does not reproduce those subclasses.

## Browser filesystem follow-up

The user requests a browser filesystem scheme if the implementation remains simple.
A proposed `browser:///...` scheme could use the origin-private filesystem (OPFS).
OPFS stores persistent files for this site. It does not expose arbitrary files on the computer.
Access to user-selected files is a separate browser capability that requires permission.

The existing editor stores saved module text in localStorage.
Do not silently change that storage or copy editor modules into OPFS.

The interpreter currently evaluates synchronously inside a worker.
Inspect the browser IO boundary before selecting OPFS calls, synchronization, and cancellation behavior.
The user confirmed OPFS as the backing store and requested a backlog entry on 2026-11-15.
The scheme name and host interface remain proposals. See D16. D15 implements location values.
The OPFS capability probe writes, reads, reopens, and removes a file in a dedicated worker.
It uses a fresh browser context and removes its test file. It does not add Rascal IO bindings.
See [the probe result](../experiments/locations/browser-storage-results.json).
A location can identify a resource even when its scheme has no installed resolver.

## Executed implementation checks

| Check | Result |
| --- | --- |
| Pinned JVM observations | 123 pass |
| Exact JVM diagnostics | 32 match |
| Native, all targets and features | 416 tests pass |
| IDE Wasm | 1,119 checks pass |
| Terminal Wasm | 1,838 checks pass |
| Chromium REPL | 151 checks pass, no page errors |
| LanguageExercise | 59 pass, 23 unsupported |
| Clippy, warnings denied | Pass |
| Rust format | Pass |
| OPFS worker capability | Write, read, reopen, and removal pass |

The native and Wasm exercise values, diagnostics, source locations, and stopping phases agree.
Both default Wasm artifacts contain 2,345,988 bytes and are identical.
The `browser-content` feature remains disabled.

Additional commands:

```sh
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
node betterrascal/tests/wasm.cjs
node scripts/repl-wasm-smoke.cjs
node betterrascal/tests/browser.cjs
python3 experiments/language-exercise/run.py --check
node experiments/locations/browser-storage-probe.cjs
```

The reference submodules remain unchanged.
