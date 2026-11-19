# Spacetime QL source audit

Date: 2026-11-16.
Scope: source inspection only. No interpreter or reference execution.
Entry: `spacetime::demo::ql::Env::QLSpaceTimeApp()`.

Current status: this is the historical 2026-11-16 audit.
See [the current dependency report](../SPACETIME_DEPENDENCIES.md) for implemented features and measured failures.

## Result

The unchanged entry requires **20 Spacetime modules** through imports and extensions.
The active single-level application uses 18 of these modules.
The other two modules support `QLSpaceTime2App()`, which shares `Env.rsc`.
They remain required when the original module is loaded.

The current runtime cannot execute this source through resource input changes alone.
Module extension, executable grammars, concrete syntax, and selected library operations remain gaps.
The browser host also lacks the required input events, mapped handlers, and Cytoscape alien widget.
These conclusions follow from source inspection. They are not executed failure results.

`QLWebApp()`, `PlainApp`, and `PlainBase` are not substitutes for the requested entry.
The requested entry retains the original QL parse trees, holes, contract, VM, trace, replay, and view.

## Evidence and source identity

The audit read `AGENTS.md`, `docs/PLAN.md`, `docs/DECISIONS.md`, and the relevant `docs/DISCOVERY.md` sections.
The audit also read the current Rust bindings and selected pinned reference sources.

| Source | Revision observed with `git rev-parse HEAD` |
| --- | --- |
| `../spacetime` | `68c141d7da1bb8d651af686851cc53a5950ecbbf` |
| `rascal` | `92135ec11c531a9d92697ba4ea158f16a496d119` |
| `salix-core` | `3a803dfd11ede584201f43a741a9ef56b62da5c2` |

Spacetime contains untracked Polyglot sources. The closure below does not reach them.
The interpreter worktree contains pre-existing staged and untracked files. This audit does not change them.
Spacetime declares Rascal 0.43.0, rascal-lsp 2.23.0, and salix-core 0.3.1-SNAPSHOT in `../spacetime/pom.xml:28–43`.
Those dependency versions do not establish compatibility with the pinned source revisions.

Source notation in this report:

- `S/` means `../spacetime/src/main/rascal/spacetime/`.
- `R/` means `rascal/src/org/rascalmpl/library/`.
- `X/` means `salix-core/src/main/rascal/salix/`.
- `src/` and `browser/` refer to this interpreter repository.
- A suffix such as `:21–36` identifies source line numbers at audit time.

## Entry and application behavior observed in source

`S/demo/ql/Env.rsc:85–99` constructs `spaceTimeContract` and calls `spacetime("QL", example(), ...)`.
The contract supplies QL initialization, updates, rendering, comparison, model migration, and message migration.
It uses `#start[Form]` and `#Model`. The entry returns `App[STModel[Model,start[Form]]]`.

`S/App.rsc:24–39` builds `webApp(makeApp(...))` around `wrapModel`, `STView`, `STUpdate`, and `wrapSubs`.
It adds Spacetime CSS and `layout.js` through `withIndex`.
`S/App.rsc:12–16` maps subscriptions to the program at the trace head and removes subscriptions while paused.
The default QL subscription callback returns an empty list.

`S/demo/ql/Base.rsc:23` parses the original `tax.myql` file into `start[Form]`.
`S/demo/ql/App.rsc:19–36` initializes holes, schema, display flags, and prompts, then evaluates to a fixed point.
`S/demo/ql/App.rsc:40–74` evaluates questions through concrete syntax patterns.
`S/demo/ql/Base.rsc:33–53` evaluates expressions through concrete syntax patterns and typed value casts.
The default expression clause throws `"Not implemented"`. It does not approximate unsupported expressions.

`S/demo/ql/App.rsc:78–105` updates an answer and renders the visible questions.
The rendering uses typed partial functions and `fieldHole`.
`S/demo/ql/Env.rsc:8–51` compares old and new answers, including removed or hidden questions.
`S/demo/ql/Env.rsc:55–81` migrates the record and messages when code changes.
Its Boolean-to-string case produces several character messages. Preserve this source behavior during comparison.

`S/VM.rsc:501–515` creates the initial QL model, initializes the trace, and derives the cache.
`S/VM.rsc:189–225` appends program interactions while preserving selection and draft correspondence.
`S/VM.rsc:233–281` applies code edits at the head or builds a draft from a past safe state.
`S/VM.rsc:323–498` handles selection, pause, resumption, migration, state edits, branches, and session images.
These operations distinguish the requested application from plain QL.

`S/core/Trace.rsc:13–65` defines generic states, steps, traces, and drafts.
`S/core/Trace.rsc:133–201` appends steps, merges consecutive inline edits, and records alignment.
`S/core/Trace.rsc:212–254` removes branches, renumbers drafts, and commits drafts without moving the head.

`S/core/Replay.rsc:13–16` executes DSL callbacks during replay and retains only sent messages from their commands.
`S/core/Replay.rsc:52–108` migrates external messages and replays them under the new code.
Program-generated messages enter a FIFO queue. Old sent messages are not replayed a second time.
The replay constructs alignment and returns an uncommitted draft.

`S/view/TraceCache.rsc:84–107` either extends the cache or derives it again.
`S/view/TraceCache.rsc:149–198` derives layout, classes, labels, and parent boxes.
`S/view/Step.rsc:59–88,132–166` derives nested steps and their folded presentation.
`S/view/Layout.rsc:92–161` computes columns and lanes.
`S/view/View.rsc:26–217` renders the application, code editor, image controls, and graph.
These view modules contain active code. They are not optional imports for the original app.

## Minimal Spacetime module closure

The table gives local dependency edges only. Every name has prefix `spacetime::`.
The line column identifies the import and extension declarations that establish each edge.
The audit computed the transitive set from `demo::ql::Env` and checked the source declarations.

| Module | Local dependencies | Source lines |
| --- | --- | --- |
| `demo::ql::Env` | `demo::ql::App`, `meta::ControlMeta` | `S/demo/ql/Env.rsc:3–5` |
| `demo::ql::App` | `VM`, `core::Contract`, `App`, `demo::Demo`, `demo::ql::Base`, `demo::ql::QL` | `S/demo/ql/App.rsc:3–14` |
| `demo::ql::Base` | `lib::holes::Hole`, `lib::holes::SalixHole`, `demo::Demo`, `demo::ql::QL` | `S/demo/ql/Base.rsc:6–10` |
| `demo::ql::QL` | None within Spacetime | `S/demo/ql/QL.rsc:3–4` |
| `demo::Demo` | None | `S/demo/Demo.rsc:1–10` |
| `lib::holes::Hole` | `core::Exception` | `S/lib/holes/Hole.rsc:3–9` |
| `lib::holes::SalixHole` | `lib::holes::Hole` | `S/lib/holes/SalixHole.rsc:9–12` |
| `App` | `VM`, `core::Trace`, `core::Contract`, `view::View` | `S/App.rsc:7–10` |
| `VM` | `core::Trace`, `core::Contract`, `core::Replay`, `core::Exception`, `view::Step`, `view::TraceCache` | `S/VM.rsc:13–18` |
| `core::Contract` | `core::Trace` | `S/core/Contract.rsc:8` |
| `core::Trace` | `core::Exception` | `S/core/Trace.rsc:3` |
| `core::Replay` | `core::Trace`, `core::Contract`, `core::Exception` | `S/core/Replay.rsc:8–10` |
| `core::Exception` | None | `S/core/Exception.rsc:1–2` |
| `view::View` | `VM`, `core::Trace`, `core::Contract`, `view::Cyto`, `view::Step`, `view::TraceCache` | `S/view/View.rsc:11–16` |
| `view::Cyto` | None within Spacetime | `S/view/Cyto.rsc:3–11` |
| `view::Step` | `core::Trace`, `view::Layout` | `S/view/Step.rsc:8–9` |
| `view::Layout` | None within Spacetime | `S/view/Layout.rsc:5–8` |
| `view::TraceCache` | `core::Trace`, `view::Layout`, `view::Step` | `S/view/TraceCache.rsc:30–32` |
| `meta::ControlMeta` | `VM`, `core::Contract`, `App`, `core::Trace`, `meta::Meta` | `S/meta/ControlMeta.rsc:3–7` |
| `meta::Meta` | `VM`, `core::Contract`, `view::View` | `S/meta/Meta.rsc:9–11` |

`meta::ControlMeta` and `meta::Meta` are the two modules outside the single-level call path.
`Env.rsc:101–102` uses them for the separate nested entry, `QLSpaceTime2App()`.
Calling `QLSpaceTimeApp()` does not call `spacetime2`, `spacetimeControl`, or `defaultControl`.
However, removing that import or nested entry changes source beyond resource input adaptation.
Therefore, **20 is the minimum original-module closure under this task's constraints**.
The 18-module count describes function reachability, not a loadable unchanged workspace.

No edge reaches `PlainApp`, `PlainBase`, `SmallStepApp`, `SmallStepEnv`, `PlainSmallStepApp`, or another DSL demo.
No edge reaches `meta::Debug`, `Generate`, `SpaceTimeDSL`, `Compose`, `IDE`, or `Polyglot`.
The package name “meta-Salix” does not require these unrelated meta-language modules.
Preserve the import cycles between VM, View, Contract, Trace, and their helpers.
Do not concatenate modules or replace extension with import to remove those cycles.

### External declarations and supplied source candidates

The 20 modules directly name these 21 external modules:

```text
Exception IO List Map ParseTree Set String Type ValueIO
analysis::graphs::Graph analysis::graphs::LabeledGraph
lang::json::IO lang::std::Id lang::std::Layout
salix::App salix::Core salix::HTML salix::Index salix::Node
util::Maybe util::Memo
```

The current native-module list is `src/session/modules.rs:55–75`.
It supplies selected declarations, not complete upstream module implementations.
For example, native `IO` supplies only `print` and `println` in `src/session/library.rs:66`.

With the current native modules as dependency boundaries, the source inventory contains 37 candidate modules:

- The 20 Spacetime modules above.
- Seven Salix modules: `App`, `Core`, `HTML`, `Index`, `Node`, `Diff`, and `util::LCS`.
- `vis::Text`, imported by `X/Diff.rsc:16`.
- Nine further standard modules: `ValueIO`, `Relation`, `analysis::graphs::Graph`, `analysis::graphs::LabeledGraph`, `util::Memo`, and four `lang::std` modules.
- The four grammar modules are `Id`, `Layout`, `Whitespace`, and `Comment`.

Relevant declarations are `X/App.rsc:12–20`, `X/Diff.rsc:11–16`, `X/Core.rsc:15–21`, and `X/HTML.rsc:12–15`.
See also `R/analysis/graphs/Graph.rsc:22–27`, `LabeledGraph.rsc:13–16`, and `R/lang/std/Layout.rsc:11–12`.
`R/ValueIO.rsc:15` imports Type. `R/util/Memo.rsc:1–11` has no imports.
`Relation` is not a current native module and remains a source dependency of both graph libraries.

This 37-module inventory is not an executable workspace claim.
It stops at current native bindings and thus differs from the complete upstream standard-library source closure.
Supplying `ValueIO.rsc` does not implement its Java primitives.
Supplying the original Type source does not add `subtype` to the current native Type binding.
The loader skips native dependencies in `src/session/modules.rs:504–506`.

## Actual effects and unused imports

| Phase | Active requirement | Evidence and distinction |
| --- | --- | --- |
| Module initialization | Project resource locations | `S/demo/Demo.rsc:7–10` defines `demos` and `staticRoot`. Location construction itself does not read files. |
| Entry call | Read and parse `ql/tax.myql` | `S/demo/ql/Base.rsc:23`. This uses the location overload of ParseTree parse, not a string-only parse. |
| Contract initialization | Create a grammar parser callback | `S/core/Contract.rsc:33,53–55`. This needs `parser(type)` even before a code edit uses the callback. |
| Initial render and later renders | Inspect the image directory | `S/view/View.rsc:43–46,243–248` calls `exists`, `listEntries`, `isFile`, and `getFileLength`. An absent directory still requires a real `exists` operation. |
| Answer update | Parse Rascal value text | `S/lib/holes/Hole.rsc:101–111` calls `readTextValueString` for non-string holes. Boolean and integer QL answers use this path. This operation parses memory input and does not read a file. |
| Hole validation | Check type subtyping | `S/lib/holes/Hole.rsc:71–78,96` calls `subtype(typeOf(...), carrier(...))`. This occurs during initialization and updates. |
| Code edit | Parse replacement QL text | `S/VM.rsc:265–280`, through `Contract.parseRegion`. The default origin is `unknown:///` in Contract. |
| State edit | Parse a typed model from text | `S/VM.rsc:290–320` calls `readTextValueString(modelType, source)`. This is not file IO. |
| Save image | Create a directory and write binary values | `S/VM.rsc:451–462` calls `exists`, `mkDirectory`, and `writeBinaryValueFile`. It writes a real session image. |
| Load image | Read binary values | `S/VM.rsc:465–485` calls `readBinaryValueFile(#value, ...)`, then restores trace, draft, selection, and pause state. |
| Error reporting | Print save/load failure details | `S/VM.rsc:460,483`. `IO` is not wholly unused. |
| Static resource request | Find or return a file response | `X/App.rsc:147–156` uses `findResources` and `fileResponse`. The `/` boot route does not read these assets. |
| Browser rendering | Run layout and graph code | `S/App.rsc:34–35`, `S/view/Cyto.rsc:267–271`. These are browser effects, separate from Rascal file IO. |

`R/ValueIO.rsc:24–31,60–67` establishes the upstream file-length, text-reader, and binary-reader/writer signatures.
Do not replace the text reader with JSON parsing. Rascal value syntax and typed ADT reading are distinct requirements.
Do not replace binary session images with a different format and call them reference-compatible.

The image ADT omits the contract because the contract contains functions (`S/VM.rsc:40–46`).
This omission does not make all possible nested sessions serializable. No session-image reference execution occurred here.

Imports outside the active single-level path still affect source loading:

- `Env` imports `ControlMeta` for the separate nested entry. The single-level call does not execute its Control grammar.
- `View` imports ValueIO, but its file-length call is active. ValueIO is not an unused import there.
- `Hole` uses ValueIO and Type for active validation and answer conversion.
- `Layout` imports `util::Memo` for `@memo=maximumSize(16)` at `S/view/Layout.rsc:172`.
- `Cyto` imports App and Index without calling `webApp`, `makeApp`, or `withIndex` in that module. Other closure modules require those modules.
- Salix Diff retains LCS and vis::Text source dependencies even when a selected diff path does not call them.

No process, Python kernel, ValueIO file read, or binary image write occurs in the QL expression evaluator itself.
The VM and surrounding view introduce persistence. Other DSLs' external process requirements do not belong in this closure.

## Grammar, module, and value requirements

The following requirements are observed in source. Their current support classification follows in the next section.

| Area | Exact requirement and source |
| --- | --- |
| Module extension | Env extends QL App. QL App extends Base. Base extends Hole and SalixHole. QL extends standard Layout and Id. `S/demo/ql/{Env:3,App:8,Base:6–7,QL:3–4}`. |
| Grammar fields and start type | Form has `title` and `questions`. Questions have `cond`, `then`, `else`, `prompt`, `name`, `type`, and `expr`. `S/demo/ql/QL.rsc:6–27`. |
| Lexical syntax | Quoted strings use a complemented character class. Integers have an optional minus. `S/demo/ql/QL.rsc:9–13`. |
| Disambiguation | Dangling-else restriction `() !>> "else"`, keyword exclusion for Id, priorities, left associativity, non-associativity, and brackets. `S/demo/ql/QL.rsc:23,32–55`. |
| Imported lexical boundaries | Id has preceding and following restrictions. Standard layout extends Whitespace and Comment. `R/lang/std/Id.rsc:11`, `Layout.rsc:11–19`. |
| Concrete patterns | Typed fragments, typed holes, and a `Question*` hole. `S/demo/ql/App.rsc:40–74`, `Base.rsc:29–50`. |
| Tree operations | `f.top.questions`, `/Question q := f`, `q has name`, `q.\type`, and interpolation to source text. `S/demo/ql/App.rsc:26–34`, `Base.rsc:25–35`. |
| Dormant Control grammar | Layout, lexical restrictions, concrete construction, and `parse(#start[Control], "")`. `S/meta/ControlMeta.rsc:20–28,74–77,105`. Loading Env still encounters these declarations. |
| Generic ADTs and callbacks | `STModel`, `Image`, `Trace`, `Draft`, `RState`, `ModelStep`, `TraceCache`, `DSLContract`, generic aliases, and higher-order callbacks. `S/VM.rsc:20–46`, `core/Trace.rsc:13–65`, `core/Contract.rsc:15–38`. |
| Constructor defaults | Contract defaults refer to other fields, including `view`, `syntax`, `parser`, and `printer`. `S/core/Contract.rsc:25–38`. |
| Open ADTs | VM, Contract, and QL Base add constructors to Salix `Msg`. Hole adds constructors to `STException`. `S/VM.rsc:52–60`, `core/Contract.rsc:13`, `demo/ql/Base.rsc:57`, `lib/holes/Hole.rsc:32–37`. |
| Qualified constructors | `Msg::subMessage`, `Msg::selfMessage`, `Msg::snapshotMessage`, and `Msg::codeEdit` occur as first-class functions. `S/App.rsc:15`, `VM.rsc:72,509`, `view/View.rsc:33,226`, `core/Contract.rsc:65`. These prefixes name the ADT, not a source module. |
| Relations and maps | Labelled projection, ternary relation indexing, relation rows, list relations, and map composition. `S/core/Trace.rsc:73,100–114,217`, `view/TraceCache.rsc:126,187`, `view/Step.rsc:63–65`. |
| Tags | `@description` occurs in several active modules. Layout has the executable `memo` expression tag. `S/App.rsc:19`, `VM.rsc:63`, `view/Layout.rsc:172`. |

Module extension is not equivalent to import.
The pinned interpreter records transitive extensions and merges module environments in `rascal/src/org/rascalmpl/semantics/dynamic/Import.java:274–300` and the following implementation.
Do not flatten or rewrite these modules to bypass that semantic requirement.

## Current support: observations and inferences

### Observed implementation limits

These are direct source observations. No application probe ran in this audit.

1. The executable module parser defines `import`, but no `extend` declaration.
   See `src/command.rs:1326–1331` and the `Command` declaration near line 395.
   `docs/MODULES_REIFICATION.md:153` also records extension and grammar imports as outside that increment.
2. Executable ParseTree support supplies selected Tree declarations only.
   `src/session/parse_tree.rs:1,87–90` states that runtime tree semantics remain unimplemented.
   The native call export table has no `parse` or `parser` function (`src/session/library.rs:59–73`).
3. The separate `prepare_grammar_module` API is not executable module support.
   `src/grammar_module.rs:133–178` explicitly excludes imports, fields, concrete fragments, and functions.
4. Native Type exports only `typeOf` and `typeCast` (`src/session/library.rs:70`).
   It does not export the `subtype` operation required by Hole.
   Upstream Type declares `subtype(Symbol,Symbol)` at `R/Type.rsc:214–218`.
5. ValueIO, Relation, graph modules, Memo, and standard grammar modules are absent from the native-module list.
   Their source must be supplied or their required behavior must be implemented explicitly.
   Missing source produces `ModuleImport` in `src/session/modules.rs:504–529`.
6. Set's current exports omit `getOneFrom` (`src/session/library.rs:56–58`).
   Layout calls it in `S/view/Layout.rsc:26`.
7. Tag validation rejects expression tags and names outside its inert subset.
   The subset does not include `description`. See `src/command.rs:2660–2679`.
8. Qualified value lookup interprets a prefix as a module name.
   See `src/session.rs:511–535,581–587`. There is no ADT-qualified constructor lookup in that path.
9. The current command and value evaluator sources have no implementation of map composition `o`.
   The audit searched `src/command.rs`, `src/value.rs`, and `src/session.rs`.
   The cache uses `c.cls o c.last` in `S/view/TraceCache.rsc:187`.
10. The browser adapter permits only its selected tags, attributes, and patches.
    It rejects `salix-alien`, input types other than button, non-click decoders, mapper IDs, properties, and extra data.
    See `browser/frame-bootstrap.js:20–52`.
    It ignores application head scripts and rejects commands and subscriptions at lines 131–150.

Generic functions, generic ADTs, keyword defaults, shared imported ADTs, and ordinary workspace imports already exist.
Do not report those complete categories as absent.
Their exact interaction with this closure remains untested.
See the implemented D12 and D13 records in `docs/DECISIONS.md` and the current module type-merging code.

### Inferred application blockers and unresolved cases

| Inference | Evidence | Limit of the conclusion |
| --- | --- | --- |
| Original Env will stop before QL execution. | Its first dependency declaration is `extend`, outside the executable parser subset. | Main must record the actual native and Wasm error, location, and stage. No exact diagnostic is asserted here. |
| Fixing extension alone cannot execute QL. | Grammar declarations, concrete patterns, start types, and parser callbacks remain required. | The first later failure depends on load order and implemented increments. |
| Binding tax input as a string removes only resource resolution. | Base still calls parse, and Contract still constructs a parser callback. | A string adapter cannot supply a replacement AST or replace the VM. |
| Initial model validation needs more Type support. | `newHole` calls `checked`, which calls `subtype`. | The exact generic/default dispatch path needs a reference comparison. |
| Answer conversion needs ValueIO even without persistence. | Boolean and integer holes call `readTextValueString`. | Do not classify this as filesystem access. Error parity also needs checks. |
| Initial rendering needs filesystem behavior. | `savedImages` calls `exists` unconditionally. | Returning a constant false changes observable behavior and is not an established adaptation. |
| First-class ADT-qualified constructors need additional resolution behavior. | The original uses `Msg::...`; current lookup uses module prefixes. | Do not rename them in source. Confirm the failure and reference result with a small case. |
| Trace/cache execution can expose further relation and composition gaps. | Ternary indexing, named projection, and map composition occur in active helpers. | Existing relation support covers selected cases. Do not mark every relation operation unsupported. |
| The current browser host cannot render or operate this app. | QL uses tables, inputs, properties, and mapped views. Spacetime adds editors and an alien graph. | This remains true even after successful headless execution. |
| Trace's binary `min` calls require visibility checks. | `S/core/Trace.rsc:88` calls binary min but directly imports List, Set, and Graph, not Math. | Do not assume dependency imports re-export Math. Main's JVM run must establish this source's behavior. |

`R/analysis/graphs/Graph.rsc:157–165` implements reachability in Rascal through relation selection.
Therefore, graph support is not intrinsically a Java or host requirement.
`R/analysis/graphs/LabeledGraph.rsc:16` supplies the labelled relation alias.
Its remaining declarations still matter when loading unchanged source.

## Smallest faithful integration route to assess

This section defines a bounded check sequence. It does not approve or implement architecture.

1. Assemble the original 20-module Spacetime closure as explicit module sources.
   Add the seven Salix modules and the applicable standard source dependencies listed above.
   Keep native library boundaries visible in the workspace manifest.
2. Preserve the original QL grammar, concrete patterns, Hole values, contracts, VM, replay, and graph data.
   Do not use `plainApp`, `QLWebApp`, `PlainBase`, or a hand-built QL ADT as acceptance substitutes.
3. For a resource-only probe, supply the exact `tax.myql` text and an explicit origin through a recorded adapter.
   Changing only how `example()` obtains text can remove the project resolver requirement.
   Keep the real `parse(#start[Form], ...)` operation and preserve source positions.
   This adapter remains a proposal. This audit does not create it or claim that it executes.
4. Run the original entry on the pinned JVM and record import, initialization, boot, and begin separately.
   Use a read-only image directory or an isolated writable test directory outside the source checkout.
   Do not send save or load messages against the reference checkout.
5. Run the same supplied workspace in native Rust and production Wasm.
   Record the first actual diagnostic and its source location separately for each target.
   Keep later source-inferred blockers separate from that observed failure.
6. Once prerequisites work, test `wrapModel` and `STUpdate` without a DOM before browser integration.
   This retains the original VM. It is a component test, not completion of `QLSpaceTimeApp()`.
7. Compare original boot and begin responses before considering a browser host extension.
   The present Counter host cannot host this app. Any wider host interface requires a separate confirmed decision.

Useful VM comparison cases retain the original callbacks:

- Initialize the exact tax form and compare holes, prompt text, visibility, head, and fresh IDs.
- Send an answer through `subMessage(updateQuestion(...))` and check the new trace state.
- Select a past state, edit code, and compare draft states and alignment.
- Commit or discard a draft. Check that commit does not move the live head.
- Resume at a prior state and check subsequent branch behavior.
- Change `hasMaintLoan` from Boolean to string and check the original message migration.
- Parse invalid code or an invalid typed answer and compare errors and locations.

`S/eval/QLInputs.rsc:13–32` provides answer selection and a Boolean-to-string edit for later comparisons.
It is a useful test input source, not an import dependency of the application.
Do not assume malformed numeric input is harmless in the `Msg(str)` field path.
The catching `holeInput` helper belongs to the distinct `Msg(Hole)` overload (`S/lib/holes/SalixHole.rsc:16–20,27–48`).

D2 confirms the shared parser direction. D8 leaves grammar-value storage unselected.
D13 confirms explicit workspace sources. D16 confirms OPFS but leaves the interpreter IO interface unselected.
D18 confirms only the first restricted interactive Content host.
No new parser representation, filesystem bridge, alien execution policy, or browser permission follows from this audit.

## Required inputs and assets

| Input or asset | Role and source |
| --- | --- |
| `S/demo/ql/tax.myql` | Exact initial form, including its existing prompt text. Base reads it at line 23. |
| `S/demo/ql/images/.gitignore` | Directory placeholder. It is not a saved image. View excludes this filename at line 248. |
| `S/demo/ql/images/` | Original save/load directory, selected by `Env.rsc:98–99`. Image names are runtime input. |
| `S/spacetime.css` | Main application style, requested by `S/App.rsc:34`. |
| `S/layout.js` | Panel toggles and resize behavior, requested by `S/App.rsc:35` and referenced by `View.rsc:18–23`. |
| `X/salix.js` | Original JVM web client's startup, patching, event, command, and alien interfaces. Index requests `/salix/salix.js` at `X/Index.rsc:31–38`. |
| Cytoscape 3.23.0 | External script at `https://cdn.jsdelivr.net/npm/cytoscape@3.23.0/dist/cytoscape.umd.js`, requested by `S/view/Cyto.rsc:269`. No local asset is selected by this code. |
| Generated graph scripts | `S/view/Cyto.rsc:15–17,160–225,267–271` creates alien registration, patch, and click code. Preserve their interface when assessing compatibility. |
| `S/meta.css` | Used by the separate Control/meta application through `S/meta/Meta.rsc:41` and `ControlMeta.rsc:94`. Not requested by single-level QLSpaceTimeApp. |
| `S/eval/programs/ql/{small,medium,large}.myql` and variants | Optional later inputs. They are not required for the initial entry. |

`S/meta/compose.css`, `meta/example.stdsl`, other DSL inputs, benchmark results, and Python tools are outside this entry's closure.
The original manifest identifies the source root in `../spacetime/META-INF/RASCAL.MF:1–3`.
The current runtime uses explicit sources instead of Maven or project lookup.

## License notice findings

The audit searched hidden and ordinary Spacetime paths, excluding `.git`, for license, notice, and copying filenames.
It found no such file in the checkout.
It also found no copyright, SPDX, or license statement in the 20-module closure, five local assets, README, or POM.
This is an observed absence of notices. It does not establish permission to redistribute Spacetime source or assets.

Rascal and Salix notices do not establish the license of Spacetime's own files.
Retain applicable upstream notices if the main task copies reference sources into a workspace artifact.
`R/analysis/graphs/{Graph,LabeledGraph}.rsc:1–7` and `R/lang/std/{Id,Layout}.rsc:1–7` carry EPL v1.0 notices.
Also inspect `rascal/LICENSE` and `salix-core/LICENSE.md` when packaging those inputs.
The external Cytoscape asset needs its own upstream notice check if it is later vendored.
This audit does not download or redistribute that asset.

## Checks, changes, and limits

Changed file: `docs/tasks/SPACETIME_SOURCE_AUDIT.md` only.
Interface changes: none. Runtime implementation: none. Architecture decisions: none.

Executed checks:

- Read the project instructions, plan, decisions, investigation, and relevant source files with line numbers.
- Read repository and submodule revision IDs and worktree status.
- Computed the Spacetime transitive import/extension set with an in-memory Python traversal.
- Computed source candidates with the current native-module list as a dependency boundary.
- Checked dependency declarations against the cited sources.
- Searched native exports, qualified lookup, tags, ParseTree support, and browser rejection paths.
- Searched Spacetime notice filenames and notice text in the audited scope.
- Rechecked the 20-module count and the existence of all five local assets.
- Checked report whitespace and code-fence pairs.

The declaration scanner is an inventory aid. It is not a Rascal parser or a module-load test.
Standard-library documentation examples can repeat import names. Set traversal removes those repeated names.
No unresolved source filename occurred in the 37-module candidate scan.

No native evaluation, Wasm evaluation, JVM import, browser interaction, build, or test suite ran in this audit.
The main task owns those checks and the minimal workspace artifact.
Do not interpret a source-inferred blocker as an executed unsupported result.
Do not interpret this report as approval to implement a new architecture.
