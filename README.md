# Rascal in WebAssembly

The [runtime website](https://jbdoderlein.github.io/rascal-wasm-interpreter/) includes a small browser REPL
and the [SpaceTime DSL gallery](https://jbdoderlein.github.io/rascal-wasm-interpreter/examples/spacetime/).
BetterRascal remains a separate IDE and repository.
See [the website build and deployment instructions](docs/WEBSITE.md).

This project implements a useful Rascal subset in Rust for execution in a browser through WebAssembly.
The first product target is a browser REPL.
BetterRascal (in the separate `../BetterRascal` repository) supplies the BetterOCaml editor interface with a module editor and a Rascal REPL.
Module execution and user-defined syntax are early targets.
Salix support is a long-term target.

## Build and package

Build the private SDK with `python3 scripts/package.py`.
Add `--library salix --library spacetime` to produce optional library packs.
Build the separate IDE from `dist/runtime/`.
See [packaging and hosting](docs/PACKAGING.md) for the commands, archive layout, notices, and hosting requirements.

## Current state

The repository contains the Rust interpreter, owned library sources, and executable comparison cases.
The parser accepts runtime grammar data and retains shared forests, ambiguity, and nullable cycles.
It now prepares a restricted grammar-module syntax from source, including lexical rules, layout, precedence, and associativity.
The browser REPL executes a basic language subset in a dedicated worker.
It supports typed and inferred variables, closures, collections, positional ADT fields, tuple projections, and destructuring.
It supports core pattern matching with list splits, set selection, and search in conditions and comprehensions.
Generic functions and ADTs, keyword defaults and fields, varargs, function dispatch, and switch are implemented.
Editor modules accept selected inert documentation tags. Boolean expressions support enumeration. The unchanged Salix Node module passes source execution checks.
Editor modules support local dependencies. Current types support reification and typed type-value matching.
Map generators, accumulating statements, and visit strategies are implemented.
General nodes support string-call construction, keyword updates, patterns, indexing, slices, and visits.
Single Rascal functions and constructor functions can be collection keys. The extracted Salix encoding code passes handler-cache checks.
It also supports control flow, interpolation, templates, comprehensions, reducers, default values, aliases, assertions, and context-preserving interruption.
Selected library bindings supply collection operations, text operations, Boolean conversions, and node inspection.
The default-off `browser-content` feature displays static HTML in a sandboxed iframe.
The separate `browser-salix` feature runs interactive application documents with their original CSS and JavaScript.
[SpaceTime QL](examples/spacetime-ql/README.md) now has a standalone page with selected answer and trace interaction checks.
The [SpaceTime DSL gallery](examples/spacetime-dsls/README.md) adds tabs for QL, Kata, Logo, SSLogo, and Meta Logo.
Parsed modules are reused within a session. Nested runtime values share immutable storage.
See [the performance result](docs/PERFORMANCE.md) for measured startup and native/JVM callback comparisons.
See [the browser adapter](browser/README.md) for source roots, project resources, and asset mappings.
The terminal interface provides a `rascal>` prompt, multiline continuation, command history, and keyboard controls.
The user approved Rust, the shared parser engine, worker execution, and explicit module sources on 2026-11-06.
The user approved the session scope store and tracing collector for closure ownership.

The initial investigation used these revisions:

| Reference | Revision | Declared version |
| --- | --- | --- |
| `rascal/` | `01991b1c25ea380044ce082eac799ac8ab44cccc` | `0.43.2-SNAPSHOT` |
| `salix-core/` | `3a803dfd11ede584201f43a741a9ef56b62da5c2` | `0.3.1-SNAPSHOT`, depends on Rascal `0.43.0` |

The selected Salix and QL checks execute against these pinned sources.
The owned copies retain their original bytes and notices. The reference submodules are no longer build dependencies.

## Scope and priorities

1. Execute source in a browser REPL with persistent session bindings and useful errors.
2. Load and execute a small module from browser-supplied source.
3. Define grammars, parse text, and use concrete syntax in the browser.
4. Expand the language subset through comparison with the reference interpreter.
5. Add Salix support when the language runtime supports its requirements.

Use the approved shared engine for base Rascal syntax and user-defined languages.
It is a central requirement, not an optional final extension.
The initial REPL can support fewer features while grammar support develops.

The browser must not require a JVM or a remote parser service to execute new source.
General Java interoperability and the complete Rascal packaging system remain outside the requested scope.

## Project documents

- [Source investigation](docs/DISCOVERY.md): language semantics, implementation risks, and reference tests.
- [BetterRascal](docs/BETTERRASCAL.md): editor interface, module reload behavior, and checks.
- [Module tags and enumeration](docs/MODULE_TAGS_ENUMERATION.md): unchanged Salix Node source execution and Boolean generator search.
- [General nodes](docs/NODES.md): Salix event records, node patterns, fields, slices, and traversal.
- [Callable equality](docs/CALLABLE_EQUALITY.md): function keys, retained scopes, and Salix partial-application checks.
- [Traversal and accumulation](docs/TRAVERSAL.md): map generators, append targets, visit strategies, reference checks, and limits.
- [Module dependencies and reification](docs/MODULES_REIFICATION.md): editor imports, shared ADTs, reloads, and type values.
- [Salix language prerequisites](docs/SALIX_PREREQUISITES.md): the four completed prerequisites and their limits.
- [Core matching](docs/MATCHING.md): supported patterns, reference behavior, and executed checks.
- [Maven plugin](docs/MAVEN_PLUGIN.md): package a Salix application of a JVM Rascal project.
- [Project plan](docs/PLAN.md): stages and completion criteria.
- [Architecture decisions](docs/DECISIONS.md): confirmed direction and pending choices.
- [Parser feasibility](docs/PARSER_FEASIBILITY.md): executed results and the approved parser direction.
- [Parser core](docs/PARSER_CORE.md): implemented scope, source mapping, and verification commands.
- [Grammar modules](docs/GRAMMAR_MODULES.md): supported declarations, restrictions, and a runnable example.
- [Browser REPL](docs/REPL.md): supported commands, local startup, and interruption behavior.
- [Standard library](docs/STANDARD_LIBRARY.md): supported collection, String, Boolean, Node, and Content functions.
- [Library source inventory](docs/STDLIB_PORTABILITY.md): all 479 modules and their dependencies.
- [Browser Content](docs/CONTENT.md): optional static HTML display.
- [Content runtime](docs/CONTENT_RUNTIME.md): local Request/Response callbacks and the original Salix Counter checks.
- [Basic language](docs/BASIC_LANGUAGE.md): implementation scope and closure ownership.
- [Basic language reference](docs/BASIC_LANGUAGE_REFERENCE.md): 40 pinned JVM observations.
- [Collection expressions](docs/COLLECTION_EXPRESSIONS_REFERENCE.md): 45 further JVM observations and limits.
- [Strings and generators](docs/STRING_GENERATORS_REFERENCE.md): JVM observations for templates, enumeration, quantifiers, and reducers.
- [Definedness and updates](docs/DEFINEDNESS_UPDATES_REFERENCE.md): 50 JVM observations for default values, assignment order, slices, and statement forms.
- [Field reference](docs/FIELDS_REFERENCE.md): field operations, typed expression results, and pinned JVM comparisons.
- [User language exercise](docs/LANGUAGE_EXERCISE.md): complete 82-case support inventory and reproduction commands.
- [Grammar REPL requirements](docs/GRAMMAR_REPL.md): direct grammar declarations, type values, and typed parse results.
- [Agent instructions](AGENTS.md): shared rules for contributors and coding agents.

## Start the browser REPL

```sh
./scripts/build-repl.sh
python3 scripts/serve-repl.py
```

Open `http://127.0.0.1:8000`. Enter a command at `rascal>` and press Enter.
Use Up/Down for history and Ctrl+C to interrupt.
Interrupt stops the active command and preserves the session. Reset discards the session.
The server supplies the isolation headers required for the shared interrupt flag.

## Build and check

```sh
cargo test --locked --all-targets
cargo build --locked --release --target wasm32-unknown-unknown --example parser_probe
node scripts/parser-wasm-smoke.cjs
```

The Wasm example checks the parser core in Node. It does not start a browser REPL.

Try the grammar source example:

```sh
cargo run --locked --example grammar -- examples/Example/Expressions.rsc Expr '1 + 2 * 3'
```

## Native command line

On Arch Linux, run `cd packaging/arch && makepkg -si` to install `rascal`.
To build it directly, run `cargo build --locked --release --bin rascal`.
The executable is `target/release/rascal`.

```sh
rascal
rascal MyFile.rsc arg1 arg2
rascal run my::Tool -- arg1 arg2
```

Bare `rascal` opens the REPL. To import local modules, start it from the
project root. Project commands read `META-INF/RASCAL.MF` and load local
imports as needed.
[Native launcher options and benchmark setup](docs/PROJECT_RESOURCES.md#run-a-native-rascal-project)

## Start work

Read the confirmed decisions and relevant source investigation before implementation.
Confirm unresolved architecture choices before dependent work.
Use selected reference tests to check language behavior.

## References

- [Owned source notices](THIRD_PARTY.md).
- [Optional JVM reference checkouts](experiments/README.md).
- [Pinned Rascal source](https://github.com/usethesource/rascal/tree/01991b1c25ea380044ce082eac799ac8ab44cccc).
- [Pinned Salix source](https://github.com/jbdoderlein/salix-core/tree/3a803dfd11ede584201f43a741a9ef56b62da5c2).

Run the standalone Salix Counter:

```sh
python3 scripts/build-standalone.py
python3 scripts/serve-standalone.py
```

Open `http://127.0.0.1:8002`. See [the standalone launcher](examples/standalone/README.md) for the minimal HTML and embedding API.

The [SpaceTime QL target](examples/spacetime-ql/README.md) records the minimum source group,
the executed JVM baseline, and the current Wasm and browser blockers. It is not yet a running Wasm application.

Run [plain QL](examples/plain-ql/README.md) without the SpaceTime harness:

```sh
python3 scripts/build-standalone.py --example plain-ql
python3 scripts/serve-standalone.py --example plain-ql --port 8003
```

## License

Original project code is licensed under [MIT](LICENSE).
Copied upstream code and assets retain their own licenses. See [third-party notices](THIRD_PARTY.md).
