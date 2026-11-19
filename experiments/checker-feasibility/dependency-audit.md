# Checker dependency audit

Date: 2026-11-19.
Status: source inspection, supported by the preparation and JVM results in this directory.
This audit selects no production architecture and changes no upstream source.

## Sources

The execution reference is Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.
Its POM, lines 453–460, selects TypePal `0.17.3`.
The dependency artifact SHA-256 is `c822c59ba070aca8b5421bad9d1b28e231f1589c6a067ce1068b311d4c6460e4`.
`prepare.py` verifies that hash before extracting source files.

The static closure of Checker and Summary contains 80 source modules: 43 compiler modules, 16 TypePal modules, and 21 standard-library modules.
There are also 16 module names supplied by the interpreter's native module registry.
No static import is unresolved. Dynamic imports and native class dependencies are outside this graph.
See [dependencies.json](dependencies.json) for edges, source paths, and hashes.

## Reusable analysis entry points

The complete checker driver is `rascalTModelForLocs` in `check/Checker.rsc:122`.
It accepts module locations, compiler configuration, and a code-generation callback.
`dummy_compile1` at line 113 supplies an empty compiler result. The upstream checker tests use that callback.
A code generator is not required to type check the test modules.

`check` at `Checker.rsc:587` reports module messages after that driver runs.
It is not a pure function over editor text: the driver resolves paths, parses sources, uses timestamps, and can read or write TPL files.

The core component operation is `rascalTModelComponent`, at `Checker.rsc:450`.
Its main analysis sequence is at lines 492–517:

1. Obtain named official Module trees.
2. Create a TypePal Collector with the Rascal configuration.
3. Perform Rascal pre-collection and import/extend handling.
4. Collect the trees and run the collector.
5. Create and run the Solver.
6. Attach its messages to module state.

TypePal's `collectAndSolve` at `build/typepal/analysis/typepal/TypePal.rsc:28` is a smaller public helper.
It still needs the Rascal-specific collection rules and configuration.
It does not replace cross-module name resolution or the checker driver.
A browser adapter around the core would therefore be a separate design choice. This study does not implement one.

## Native and resource boundaries

| Boundary | Upstream evidence | Current interpreter evidence |
| --- | --- | --- |
| Official source parsing | `CheckerCommon.rsc:274–306` calls `parseModuleWithSpaces(mloc.top).top`; `dummyModule` is an inline parsed Module at line 272. | `util::Reflective` is a source module. `src/standard_native.rs` registers only the Graph shortest-path source binding. No equivalent Reflective parser binding is present. |
| URI and module configuration | `ModuleLocations.rsc`, `RascalConfig.rsc`, and `CompilerPathConfig.rsc` resolve sources, libraries, generated resources, and logical module IDs. | The existing module loader and read-only project resource interface are useful inputs. They do not implement the complete upstream filesystem/configuration contract. |
| Source and dependency timestamps | `CheckerCommon.rsc:217,229,260–261` and `Checker.rsc:553` use `lastModified`. `ModuleStatus` contains `map[MODID,datetime]` at `CheckerCommon.rsc:98`. | Native IO exports only print, println, and readFile in `src/session/library.rs:67`. Date/time types also fail reduced preparation. |
| Binary TPL values | `CheckerCommon.rsc:400,457` writes and reads TModels through ValueIO. `Summary.rsc:111` reads a cached TModel. | `src/session/value_io.rs` explicitly rejects file operations. Its implemented operation is text-value parsing. A TPL cache is not available. |
| Directory enumeration | `RascalConfig.rsc:585,593` discovers source/TPL names; `Checker.rsc:606` implements checkAll with find. | The browser resource reader supplies individual reads. It does not provide directory enumeration. Whole-project discovery is separate from checking one explicit module. |
| Timing | `Checker.rsc:492,517` calls cpuTime even when verbose is false. | No Benchmark source binding is registered. A browser wall clock must not be presented as JVM thread CPU time without an explicit design choice. |
| Progress reporting | The driver and its imports use util::Monitor. | These native declarations are not registered in the current source binding table. A browser reporting policy remains to be selected. |
| Memo and version services | RascalConfig and ModuleLocations use memo annotations; SemVer supplies Java-backed predicates and version queries. | Syntax metadata and native declarations must first prepare. This study does not treat memo as inert or implement cache behavior. |
| IDE services | TypePal FailMessage imports util::IDEServices for CodeAction data and related services. | Its browse declaration is an observed eager binding failure, even though opening a browser is not needed for the small checks. |

The TypePal source modules in the closure contain no Java declarations.
Native dependencies enter through the surrounding libraries and checker configuration.
This supports source reuse. It does not establish that the current runtime can execute those sources.

## Eager native binding is a separate gate

`src/command.rs:2956–2965` rejects a source native declaration when no Rust binding is registered.
A function need not be called to prevent module preparation.
The individual probes observe this for Benchmark heapDump, IDE browse, Location relativize, UUID, SemVer, and other functions.
Therefore implementing only the functions called by the selected checker path can still leave the containing modules unloadable.
The current fixed source binding registry and any alternative treatment of unavailable declarations require separate implementation work.
Do not replace those services with successful dummy results.

## Configuration demonstrated on the JVM

The study uses upstream StaticTestingUtils and TestConfigs with a memory source root and generated-resource locations.
It passes `pathConfigForTesting()[srcs=[testModulesRoot]]` to avoid an Eclipse-style project source path.
The REPL also imports util::PathConfig directly so that a field update can find its constructor.
Without that import, the pinned evaluator raises a null pointer in ConstructorResult.fieldUpdate during setup.
The successful cases in [checker-jvm-results.json](checker-jvm-results.json) include a valid module, two expected errors, non-execution of a failing initializer, and a structural diagnostic range check.
The two error helpers return true when they detect the intended error. They do not accept the invalid programs.

## Remaining choices

Two source-reuse paths can be evaluated after the language and AST gates are cleared:

- Execute the complete upstream driver with the required native/resource services.
- Supply named official parse trees and editor dependency information to a smaller analysis adapter, while retaining Rascal's collector and solver.

The second path can reduce filesystem and cache work. Its module and diagnostic behavior must first be compared with the complete driver.
Neither path requires the Java LSP transport for the initial BetterRascal integration.
No choice between these paths is made here.
