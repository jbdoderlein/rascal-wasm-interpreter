# Bootstrap module metadata

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

The source loader accepts the `bootstrapParser` module tag.
It records the effective parser flag on the module scope.
Extensions inherit the flag. Imports do not inherit it.
Closures retain their defining scope and its flag after reload.
A failed reload does not change the previous valid scope.

## Reference evidence

`Import.java::needBootstrapParser` searches the complete source for `@bootstrapParser`.
The search includes comments and string literals.
The runtime retains this reference behavior.
`ModuleEnvironment.extend` combines the flags of the extending and extended modules.

`Expression.java::isBootstrapped` reads the defining module's flag.
Concrete object parsing in such a module uses `RascalFunctionValueFactory.bootstrapParsers()`.
That method selects the fixed `RascalParser` class.
It does not generate a parser from the module's user grammar.

Ordinary `ParseTree.parse` still calls the ordinary parser factory.
The reduced tagged module declares its own `Letter` grammar and parses it through that function.
The result is `"x"` in both JVM and native execution.

`bootstrap-reference.py` checks the reference revision and the loaded evaluator class location.
It runs eleven JVM cases and records six effective module flags.
The cases include tags, comments, strings, imports, extensions, ordinary functions, explicit parsing, and a direct shell quotation.
All eleven cases pass in `bootstrap-reference-results.json`.
The input modules are the adjacent `bootstrap-Bootstrap*.rsc` files.
No snapshot or pin changed.

## Historical implementation limit

The [bootstrap concrete increment](bootstrap-concrete-report.md) supersedes the blanket guard described below.
This section retains the earlier metadata checkpoint and its failure-phase observations.

The fixed Rascal grammar path for concrete expressions and patterns is not implemented.
Those operations return `UnsupportedOperation` in a flagged defining scope.
They do not parse a concrete fragment with an unrelated user grammar.
The check runs before concrete-pattern cache lookup.
REPL commands and REPL closures do not inherit the active module's flag.
The shell control declares its own grammar and constructs a direct quotation after importing the marked module.

The JVM can reject an unsupported concrete fragment during module import.
The runtime checks concrete expressions and patterns when they execute.
This increment does not claim equal failure phases for such fragments.
It also does not establish complete support for inline parse expressions or bootstrap modules.

Three native tests cover the supported module operations, explicit parsing, the fixed-parser limit,
import versus extension, closure retention, failed reload, and recovery.
The guard tests are runtime limitation tests. They are not successful JVM compatibility cases.

The original official grammar now passes its annotated header through production workspace preparation.
The separate `module-source-preparation.json` record identifies its current first source blocker.
A rules-only diagnostic specimen remains a separate control.

## Files and interfaces

- `src/command.rs`: retain the source flag on a prepared module and recognize the header tag.
- `src/scopes.rs`: retain the effective flag with the defining module scope.
- `src/session/modules.rs`: inherit flags through extension ancestors.
- `src/session/concrete.rs`: reject the unavailable fixed parser path before construction or pattern caching.
- `tests/checker_bootstrap.rs`: native compatibility and limitation checks.
- `tests/wasm/checker-grammar.cjs`: Wasm grammar and bootstrap checks.

The module and scope records are private internal interfaces.
No public Rust API, Wasm host import, native binding, or source ownership rule changed.

## Separate reference observation

Concrete quotation inside string interpolation reached `SyntaxError` in the pinned JVM REPL.
The direct shell quotation succeeds.
The failed observation is retained in `bootstrap-interpolation-observation.json`.
`Evaluator.noBacktickOutsideStringConstant` is a possible cause: it can skip fragment preparation for backticks inside a string.
This cause is not verified. The observation does not change the selected bootstrap semantics.
The runtime currently accepts this interpolation form. Exact compatibility for this combination remains unresolved.
