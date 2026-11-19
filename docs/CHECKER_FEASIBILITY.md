# Rascal checker feasibility

Date: 2026-11-19.
Status: initial study complete. The checker does not execute in the Rust/Wasm runtime yet.
Follow-up: [chained assignment](CHAINED_ASSIGNMENT.md) is implemented and compared.
The unchanged complete checker group now stops at `bootstrapParser` after source parsing.
The initial measurements below remain the study baseline.
The user approved this feasibility study as a language-coverage target.
No checker architecture or editor integration is implemented.

## Result

Reusing the Rascal checker is a viable direction for further work.
The pinned JVM successfully imports it and checks small modules.
The checker and TypePal are substantial Rascal source programs, so they provide a useful coverage target.
The current gaps include source syntax, official syntax trees, and native/resource services.
Adding editor underlines alone will not clear those gates.

The study uses Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119` and the TypePal `0.17.3` artifact selected by its POM.
The current Java LSP source was inspected only as an integration reference. It is not the execution baseline.

## Executed evidence

The static closure of Checker and Summary has 80 source modules and 1,206,863 source characters.
It contains 43 compiler modules, 16 TypePal modules, and 21 standard-library modules.
Another 16 module names use the runtime's native module registry.
No static source import is missing. The scan does not establish native support or cover dynamic dependencies.

All 80 source modules were submitted individually to the production non-executing preparation API.
The initial limits were 15 million interruption polls, 15 seconds, and 2 GiB address space per process.
The three interrupted cases were rerun with 60 million polls and 30 seconds:

| Result | Source modules | Limit of the result |
| --- | ---: | --- |
| Own syntax conversion accepted | 27 | Imports, initializers, function calls, and checker behavior can still fail. |
| Own preparation blocked | 53 | A concrete syntax, conversion, annotation, or binding diagnostic was reached. |

These counts describe source modules. They are not the LanguageExercise coverage count or a language-support percentage.

Both complete-group preparation and loading stop in Checker at line 195, before checking any input program.
Summary also fails before initialization. No Rust/Wasm type-checking success is claimed.
Unchanged Graph, HTML AST, and Memo modules load successfully as controls.

The pinned JVM passes 12 harness cases: seven imports and five analysis checks.
It accepts a valid module, detects a wrong return type and an undeclared name, supplies nonempty diagnostic ranges in the submitted source, and checks a module containing `1/0` without executing its initializer.
The invalid-module helpers return true when they detect the intended error.
The study also compares eight reduced language cases with the JVM. Collection results use Rascal equality, not display order.

## Measured blockers

| Blocker | Evidence | Consequence |
| --- | --- | --- |
| Chained assignment | Checker line 195: `ms.changedModules = topModuleIds = toSet(mids);`. Reduced case passes on the JVM and fails in Rust. | Blocks the checker driver itself. |
| Selection on multiple relation columns | TypePal ConfigurableScopeGraph line 208 and Collector line 881. The ternary-relation case selecting two columns passes on the JVM and fails in Rust. | Blocks scope graph operations. Single-column selection already works. |
| Annotations on local functions | Summary line 73 uses a local @memo helper. The reduced annotated case fails; the unannotated control prepares. | The original error points later at a comprehension. That comprehension is supported in reduced controls. |
| Test function modifiers | A diagnostic-only Summary copy without the local memo token reaches the test function at line 177. The reduced test declaration also fails. | Embedded source tests prevent loading the unchanged module, even when those tests are not run. |
| Additional module tags | bootstrapParser and deprecated are observed preparation failures. | Official grammar and helper modules do not prepare unchanged. Their semantics must be handled explicitly. |
| Rat and datetime types | Reduced declarations fail. The larger muRascal AST probe reaches a rat parameter; ModuleStatus contains datetime fields. | These primitive types are needed by the source closure. |
| Escaped grammar labels | The official grammar's unchanged rule body fails at `\\real`. A reduced escaped label fails and an ordinary-label control parses. | The grammar engine cannot yet load that rule body. |
| Concrete patterns with regular-symbol antiquotations | The higher-budget ComputeType probe reaches its separated-list Pattern antiquotation at line 1021. | The checker needs more concrete-pattern coverage than the current QL cases establish. |
| Source native bindings | Individual probes fail at unregistered declarations such as Benchmark heapDump and IDE browse. | Even unused functions can prevent an imported source module from preparing. |

No upstream source is changed. Altered specimens are preparation-only reductions, with explicit notes and hashes.
Removing an annotation from a diagnostic specimen does not establish support for ignoring that annotation in production.

## Official syntax trees are a separate gate

The checker dispatches on the official Rascal Module, Declaration, Expression, and Pattern sorts.
It uses concrete patterns, production labels, fields, syntax lists, and Tree source locations.
Our internal evaluator AST is not that public tree representation.
The shared grammar engine and current UPTR-style values are useful foundations, but they do not prove compatibility with the complete official grammar.

The grammar-only API intentionally rejects annotated full module text.
The study therefore also supplies a rules-only diagnostic specimen with a simple module header and the original rule body.
That specimen still fails at the escaped label.
No official interpreter-visible Module tree was produced in this study.

A later AST gate must compare parse structure, labels, separated-list bindings, reified symbols, and source ranges against the pinned JVM.
Unicode source ranges and incomplete editor text remain untested.

## Native and resource services

The TypePal source modules in this closure contain no Java declarations.
The JVM dependencies enter through checker configuration and libraries.

The complete driver expects module/path resolution, source parsing, timestamps, progress reporting, timing, and TPL value persistence.
The current browser resource interface supplies individual reads. It does not supply the complete filesystem contract.
ValueIO file operations explicitly remain unsupported.
The native source binding registry currently registers the Graph shortest-path binding.
Because unregistered declarations fail during preparation, implementing only cpuTime would not make the complete Benchmark source module load.

`rascalTModelComponent` shows a smaller core: named official trees, a configured Collector, Rascal pre-collection, import handling, collection, and Solver execution.
TypePal also provides `collectAndSolve` as a smaller helper.
An adapter around that core could reduce filesystem/cache requirements, but would still need correct module semantics and ASTs.
Choosing that adapter or the complete upstream driver is future design work.
Neither approach requires the Java LSP transport for the first BetterRascal integration.

See [the dependency audit](../experiments/checker-feasibility/dependency-audit.md) for source locations and the service matrix.

## Recommended next increments

1. Implement and compare chained assignment, then rerun the unchanged checker frontier.
2. Add multi-column relation selection and the required declaration/annotation syntax. Include evaluation order, type checks, errors, and source ranges in the comparison cases.
3. Extend grammar and concrete-pattern coverage until the official AST gate can run. Add the required primitive types along this path.
4. Select the checker service boundary from actual calls. Keep unavailable host operations explicit.
5. Run a small official checker test set in native Rust, then Wasm. Compare messages and source ranges before adding editor diagnostics.

Keep the checker in Rascal as the coverage target. A Rust rewrite of its rules would remove much of the language-coverage value and require a separate semantics maintenance effort.
This is a recommendation, not approval of a new runtime design.

## Reproduction and records

[experiments/checker-feasibility](../experiments/checker-feasibility/README.md) contains the source graph, bounds, exact results, reduced cases, and reproduction commands.
The probe is an example program using existing public Session and grammar APIs.
No interpreter implementation, BetterRascal source, public site, package feature, or runtime API changed in this study.
