# Imported function resolution: pinned JVM cases

Status: executed on 2026-11-17. All 30 observations match the recorded baseline.
Scope: JVM reference cases only. The coordinating agent owns Java inspection and runtime changes.

## Main findings for SpaceTime

The reduced fixture has the same module edges as SpaceTime Base.
`IDBase` extends `IDA` and `IDB`. `IDB` imports `IDA`.
`IDA` declares one `f(int)` clause. That clause calls a helper and reads mutable state.
The helper has a default clause in `IDA` and a primary clause in `IDBase`.
This makes the defining environment visible without relying on two competing primary helper clauses.

The first call returns `<103,103,13>` for the direct, inherited-B, and qualified-A paths.
The first two paths use Base's helper. The qualified path uses A's helper.
After Base's state changes to 20, both unqualified paths return 122. Qualified A still returns 13.
Retained function values preserve this distinction.
A later mutation changes Base's state to 40 and A's state to 2.
Previously retained values then return 142 and 14, respectively.
They retain environments, rather than snapshots of state values.

Reversing the extension declarations preserves the observed environment distinction.
The reversed fixture uses a helper offset of 1000, so its direct and inherited-B paths return 1003.
A pure-extension control returns 103 before its state changes and 132 after its state changes to 30.
A module that only imports A uses A's environment despite its own helper and state declarations.

These results distinguish inherited and imported functions with the same formal types.
They do not establish a general rule for candidate order.
Do not discard an environment distinction solely because two function alternatives have the same formal types.
This is a constraint for the runtime investigation, not a proposed runtime architecture.

The prepared source confirms the relevant SpaceTime edges:

- [Base.rsc](../../examples/spacetime-ql/generated/modules/spacetime/demo/ql/Base.rsc), lines 6–7, extends Hole and SalixHole.
- [SalixHole.rsc](../../examples/spacetime-ql/generated/modules/spacetime/lib/holes/SalixHole.rsc), line 9, imports Hole.
- [Hole.rsc](../../examples/spacetime-ql/generated/modules/spacetime/lib/holes/Hole.rsc), line 78, defines `newHole(VType)` through `checked` and `defaultValue`.

These source files explain the reduced fixture. The commands do not load the SpaceTime application.

## Executable observations

Run cases in their recorded order. They use one REPL session per JVM process.
`load-suite` starts a fresh session. Later cases intentionally share mutable module state.
All collections in the results are tuples. Display order therefore does not depend on set or map iteration.

| Case | Exact value or error class |
| --- | --- |
| `load-suite` | `void` |
| `shape-initial` | `<103,103,13>` |
| `shape-mutation` | `<20,122,122>` |
| `shape-qualified` | `<13,13,13>` |
| `shape-retained` | `<122,122,13>` |
| `retained-after-mutation` | `<142,14,142,14>` |
| `reverse-extension-order` | `<1003,1003,14>` |
| `pure-extension-control` | `<103,30,132>` |
| `import-defining-environment` | `<14,502>` |
| `imports-xy-same-formals` | `102` |
| `imports-yx-same-formals` | `102` |
| `imports-distinct-formals` | `<"X:a","Y:bool">` |
| `imports-qualified` | `<102,202>` |
| `imports-retained` | `<102,102>` |
| `imports-local-shadow` | `<102,902>` |
| `local-versus-import` | `<302,"X:a">` |
| `local-retained` | `302` |
| `local-shadow` | `<302,902>` |
| `extend-import-overloaded-values` | `<102,102,<102,902>>` |
| `patterns-xy` | `<"X:zero","Y:one","Y:default">` |
| `patterns-yx` | `<"X:zero","Y:one","Y:default">` |
| `patterns-extend-import` | `<"X:zero","Y:one","Y:default">` |
| `fail-across-modules` | `<"Y:fallback","Y:fallback">` |
| `overload-wrong-type` | `Throw` |
| `constructor-symbol-overloads` | `<token(2),token("a")>` |
| `constructor-retained` | `token(7)` |
| `constructor-wrong-type` | `Throw` |
| `qualified-unavailable-module` | `UndeclaredModule` |
| `narrow-overloaded-value` | `UnexpectedType` |
| `shape-after-errors` | `<142,142,14>` |

`IDX` and `IDY` define unrelated `f(int)` clauses with results 102 and 202.
Both import orders select 102 in these fixtures. Qualified calls return `<102,202>`.
Distinct string and Boolean alternatives remain callable.
A local primary `f(int)` returns 302 while the imported string alternative remains callable.

Overloaded values use `value(value)` when their alternatives have different argument and result types.
Retained values remain callable after a local variable named `f` receives a different function.
The local variable returns 902. The retained function keeps its earlier candidate set.
The extension/import fixture checks the same behavior after `extend IDX` and `import IDY`.

The pattern cases combine `pick(0)`, `pick(1)`, an integer clause that executes `fail pick`, and a default clause.
Both import orders and the extension/import fixture return the same pattern results.
A separate `only(int)` clause executes `fail only` and reaches another module's default clause.
Constructor cases combine `token(int)` and `token(str)` from different ADTs.
The retained constructor overload uses `node(value)` and constructs `token(7)`.
The narrow function declaration rejects the complete overload value with `UnexpectedType`.

## Exact errors and locations

[cases.json](../../experiments/imported-dispatch/cases.json) stores exact expected messages and available locations.
[results.json](../../experiments/imported-dispatch/results.json) stores complete probe observations.
The runner checks the full result records, including commands, values, messages, and locations.
Only the absolute repository prefix changes to `${ROOT}` during comparison.

| Case | Observed location |
| --- | --- |
| `overload-wrong-type` | Message: `IDXY.rsc:11,14: CallFailed([[1]])` |
| `constructor-wrong-type` | Message: `IDCtor.rsc:6,20: CallFailed([true])` |
| `qualified-unavailable-module` | `test:///repl/qualified-unavailable-module`, offset 0, length 6, `<1,0>` to `<1,6>` |
| `narrow-overloaded-value` | `IDXY.rsc`, offset 393, length 22, `<12,0>` to `<12,22>` |

The existing probe omits structured locations for `Throw`.
The runner checks their exact messages, including the file, line, and column.
It does not invent an offset or region for those errors.
The unavailable-module case also shows that REPL qualification does not expose an indirectly imported module.
The final state case succeeds after all four errors.

## Commands and provenance

Run from the repository root:

```sh
python3 experiments/imported-dispatch/run.py
```

The default command starts three independent JVM processes.
Each process must match all 30 recorded observations exactly.
To deliberately replace the recorded baseline, use:

```sh
python3 experiments/imported-dispatch/run.py --record
```

Recording first obtains observations. It then checks the new expectations in three additional JVM processes.
No command invokes Maven or javac. No command edits the reference or sibling sources.
The existing `ReferenceProbe` checks that Evaluator loads from `rascal/target/classes`.
The runner requires reference revision `92135ec11c531a9d92697ba4ea158f16a496d119` and a clean reference worktree.

[environment.json](../../experiments/imported-dispatch/environment.json) records:

- The exact JVM command and Java version.
- SHA-256 hashes for the existing probe classes and probe source.
- A combined SHA-256 hash for all 2187 compiled reference classes.
- SHA-256 hashes for the existing classpath file and each dependency JAR.
- SHA-256 hashes for the runner, cases, and all 16 fixtures.

The runner checks reference artifact hashes before and after execution.
It also checks experiment input hashes against the baseline.
`probe.log` stores the latest process output. `observations.json` stores the latest normalized observations.
The compiled artifacts identify the executed implementation. The checkout revision alone does not identify those artifacts.

Executed checks:

- `python3 experiments/imported-dispatch/run.py --record`: 30 exact observations pass in three verification processes.
- `python3 experiments/imported-dispatch/run.py`: 30 exact observations pass in three independent processes.
- Reference artifact hashes remain equal before and after each command.

## Unresolved behavior and limits

- A portable order for unrelated imported clauses with identical formal types remains unresolved.
  These exact fixtures select IDX in both import orders. This is a pinned implementation observation.
  HashMap iteration must not become a portable language guarantee.
- The probes do not determine internal candidate identity or duplicate suppression rules.
  The coordinating agent must relate these observations to the Java implementation.
- The full SpaceTime `newHole(VType)` application path is outside this reduced study.
  Passing these cases does not establish that the runtime fixes that path.
- Structured regions for runtime `Throw` remain unavailable through the existing probe.
- Constructor overloads with identical formal types across different ADTs are outside this study.
- No Rust, Wasm, browser, or runtime comparison ran in this task.

## Files and interfaces

Changed files stay within the authorized paths:

- `experiments/imported-dispatch/run.py`.
- `experiments/imported-dispatch/cases.json`, `results.json`, `environment.json`, `observations.json`, and `probe.log`.
- `experiments/imported-dispatch/fixtures/{IDA,IDB,IDBase,IDReverse,IDExtend,IDImport}.rsc`.
- `experiments/imported-dispatch/fixtures/{IDX,IDY,IDXY,IDYX,IDLocal,IDOverExtend}.rsc`.
- `experiments/imported-dispatch/fixtures/{IDCtorA,IDCtorB,IDCtor,IDSuite}.rsc`.
- `docs/tasks/IMPORTED_DISPATCH_REFERENCE.md`.

Runtime interfaces: unchanged. ReferenceProbe interfaces: unchanged.
The cases retain the existing probe input format.
Additional expected-message and expected-location fields belong to this runner. The existing Java probe ignores them.
The coordinating agent can use case names as stable comparison identifiers.
No runtime architecture decision is required for these reference-only files.
