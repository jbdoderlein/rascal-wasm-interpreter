# Module dependencies and type reification: JVM reference

Status: 124/124 JVM observations match. Two printed diagnostic checks also pass.
No runtime interface or architectural decision changes are part of this task.

## Early module findings

- A diamond initializes its shared dependency once. The observed order is leaf, left, right, diamond.
- Unqualified function lookup uses direct imports. A transitive function raises `UndeclaredVariable`.
- Qualified access requires a direct import. A transitive module raises `UndeclaredModule`.
- A direct public function supports qualified and unqualified calls.
- A private function rejects unqualified access. Qualified access succeeds on this JVM.
- A shell import reloads the named module. It reuses that module's loaded dependencies.
- Cyclic imports permit function calls after module loading.
- In the selected cycle, B initializes before A. A's initializer can call B.
- A B initializer cannot call an A function before A declares that function.
- The JVM prints this cycle error, retains the module environment, and returns `void` from the import.
- A module-name mismatch also prints an error and returns `void` from the import.
- Modules that import one base ADT can add constructors to that ADT. Both constructors pass through the base function.
- Separate modules with identical `Coin` declarations produce equal values and equal reified types. Their functions accept each other's values.
- Direct imports combine functions with different argument types into one overload set.
- For the selected identical-signature imports, both source import orders select B. Do not infer a source-order tie rule.

These are observed JVM results. They do not select a Rust loader design.
The probe records thrown exceptions separately from printed module load errors.

## Type visibility

The type cases use `TypeLeaf`, `TypeBridge`, `TypeUnrelated`, and `TypeIsolated`.
The shell imports `TypeBridge`. Only `TypeBridge` imports `TypeLeaf`.

| Access from the shell | Observed result |
| --- | --- |
| `#LeafADT` | `UndeclaredType` |
| Local variable of type `LeafAlias` | `UndeclaredType` |
| Local variable of type `LeafList[int]` | `UndeclaredType` |
| Local declaration of type `LeafADT` | `UndeclaredType` |
| `#deps::TypeLeaf::LeafADT` | Succeeds |
| Local variable of type `deps::TypeLeaf::LeafAlias` | Succeeds |
| `leafPublic` | `UndeclaredVariable` |
| `deps::TypeLeaf::leafPublic` | `UndeclaredModule` |
| `makeLeaf()` | `UndeclaredVariable` |

After a direct `TypeLeaf` import, the unqualified types and public variable succeed.
The source uses different lookup paths for types and values.
`GlobalEnvironment.getEnvironmentForName` resolves qualified types from the module heap.
It does not require a direct import.
`ModuleEnvironment.getVariable` requires a direct import for qualified values.
`UserType.Name` and `UserType.Parametric` use the selected environment's type store.

`TypeIsolated` imports no modules.
After the shell loads `TypeUnrelated`, isolated functions cannot use its unqualified alias or ADT.
Their qualified alias and ADT references succeed.
Thus, loaded unrelated modules do not supply unqualified types to an isolated module.
The qualified type result requires the target module to exist in the heap.
The tests do not establish automatic loading through a qualified type reference.

## Reification findings

- Primitive type symbols match the upstream tests. Their definitions are empty.
- List, set, map, labeled tuple, relation, list relation, function, and reified-type symbols match structural expectations.
- `#Count` equals `#int`. The scalar alias name is absent from the symbol.
- `#Sequence[str]` has the list-of-string symbol. Its definitions are empty.
- A map literal with `#Count` and `#int` as separate keys throws `MultipleKey` through the probe's `Throw` exception.
- `#Box[int].symbol` is `adt("Box",[int()])`.
- Its definition key is the open declaration symbol `adt("Box",[parameter("T",value())])`.
- The instantiated symbol is absent from the definition keys. This is an observed `false` result.
- Recursive ADT definitions include the recursive ADT symbol.
- Reconstruction with `type(symbol,definitions)` preserves equality for the selected primitive, container, and generic ADT cases.
- An integer symbol argument or integer definitions argument raises `UnexpectedType`.
- Typed `type[int]`, `type[Box[int]]`, and `type[Msg(str)]` patterns accept the corresponding reconstructed value.
- A `type[str]` pattern rejects a reconstructed integer type.
- The selected structural `type(s,d)` pattern returns `false`. Field access and typed patterns succeed separately.
- Equal reconstructed container types retrieve the same map key. Different container types remain distinct keys.

The shared base module and its consumer have compatible `Message` values.
Their reified values differ because the consumer sees additional constructor definitions.
Two unrelated modules with identical `Coin` declarations have equal reified values.
A third module declares `Coin` with a different constructor.
Its values pass a `Coin` parameter and match a `type[Coin]` pattern.
Its reified symbol is equal, but its reified value differs because its definitions differ.
These cases distinguish type compatibility from reified value equality.

## Selected Salix checks

The probe imports the original Counter and Core from the pinned Salix source.
`#Msg` has the symbol `adt("Msg",[])`.
`#Msg(str)` is a function type with `Msg` as its result and one string parameter.
It is not a parameterized `Msg` ADT.
Both reified values contain equal definition maps.
Those maps include the Counter constructors `inc` and `dec`.
Reconstruction, a typed function-type pattern, and distinct map keys all succeed.
These checks do not execute Salix rendering or an event host.

## Diagnostic boundary

The unchanged probe catches thrown exceptions and records static/parser locations.
Module loading can record and print errors without throwing an exception to the probe.
The environment file retains the complete probe output.

The mismatch import returns `void` and prints `ModuleNameMismatch` advice.
The diagnostic location is `test:///repl/mr-mismatch`, offset 0, length 22.
A later qualified function call raises `UndeclaredVariable` because loading did not declare that function.

The early cyclic initializer prints `UndeclaredVariable` for `earlyA` in `CycleEarlyB.rsc`.
Its location is offset 93, length 6, line 4, columns 24–30.
The import returns `void`. A later call to the declared B function succeeds.
Qualified shell access to B still raises `UndeclaredModule` because the shell did not import B directly.
This last error does not prove that the failed initializer has a usable value.

The qualified private function case is `mr-private-qualified`.
It evaluates `deps::Leaf::hidden() == 9` to `true`.
The separate `mr-private-unqualified` case raises `UndeclaredVariable`.
The earlier D11 unqualified visibility check does not establish the qualified result.
The fixtures retain both results from the pinned JVM.

## Files and reproduction

- `experiments/reference/module-reification-cases.json`: ordered commands, session boundaries, and expected results.
- `experiments/reference/module-reification-results.json`: actual values, exception messages, and available locations.
- `experiments/reference/module-reification-environment.json`: revisions, Java version, command, probe output, counts, and SHA-256 hashes.
- `experiments/reference/modules/deps/*.rsc`: bounded source modules for these cases.
- `docs/tasks/MODULE_REIFICATION_REFERENCE.md`: this report.

Read `run_command` from the environment JSON and execute that argument array from the repository root.
The command uses the existing compiled `ReferenceProbe` and `build/classpath.txt`.
Its fifth path argument supplies `salix-core/src/main/rascal` as the additional source root.
No Maven build or probe compilation is required for this recorded environment.
The probe rejects an evaluator class loaded outside `rascal/target/classes`.
The environment hashes identify the reused probe, classpath, evaluator, fixtures, and dependency modules.

The final run exits with code 0. All 124 observations match their expectations.
Two additional checks match the printed module diagnostics, including their exact locations.
JSON structure, case/result correspondence, unique case names, and all recorded hashes pass.
Both reference submodules remain clean.

Successful semantic cases compare Booleans.
Setup commands compare `void`. Negative cases compare exception classes.
No fixture compares unordered collection display order.
The result messages retain unordered values only as diagnostic evidence.
The probe does not check message text or locations against expectations.
Those fields remain reviewable observations.

## Limits and interfaces

No runtime files or reference submodules changed.
No runtime interface changed. The JSON uses the existing `ReferenceProbe` case format.
`expectedPrintedDiagnostic` is supplementary metadata. The probe ignores this field.
A separate Python check compares this metadata with the recorded probe output.
No architectural decision is part of these fixtures.

The identical-signature overload result depends on candidate enumeration.
`ModuleEnvironment` stores imports in a Java `HashMap`.
The selected JVM returns B in both tested source orders.
This is a bounded observation, not a portable source-order rule.

The structural `type(s,d)` match failure needs further investigation before general constructor-pattern support is claimed.
The module-load error cases establish printed errors and retained function declarations.
They do not establish a complete failed-module recovery policy.
The cases do not cover extension cycles, all ADT name collisions, grammar visibility, or every Salix decoder.
Rust and Wasm comparisons remain the runtime contributor's work.

## Reference sources

- [Import.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L251): dependency reuse and shell reload.
- [Import.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L326): cycle loading guard and module-name check.
- [Import.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L375): load error recording.
- [Module.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Module.java#L55): types, functions, then global initializers.
- [ModuleEnvironment.java](../../rascal/src/org/rascalmpl/interpreter/env/ModuleEnvironment.java#L499): qualified lookup.
- [ModuleEnvironment.java](../../rascal/src/org/rascalmpl/interpreter/env/ModuleEnvironment.java#L599): direct public overload collection.
- [CyclicImports1.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/imports/CyclicImports1.rsc): upstream cycle tests.
- [Reification.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Reification.rsc): upstream symbol and definition tests.
- [Type.rsc](../../rascal/src/org/rascalmpl/library/Type.rsc#L19): reified type fields and constraints.
- [TypeReifier.java](../../rascal/src/org/rascalmpl/types/TypeReifier.java#L48): definition generation.
- [TypeReifier.java](../../rascal/src/org/rascalmpl/types/TypeReifier.java#L175): generic definitions use declared open symbols.
- [Expression.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L2299): `type(...)` reconstruction.
- [Core.rsc](../../salix-core/src/main/rascal/salix/Core.rsc#L30): shared `Msg` declaration.
- [Core.rsc](../../salix-core/src/main/rascal/salix/Core.rsc#L365): `#Msg` and `#Msg(str)` decoding.
- [Counter.rsc](../../salix-core/src/main/rascal/salix/demo/basic/Counter.rsc#L26): `inc` and `dec` extensions.

- [GlobalEnvironment.java](../../rascal/src/org/rascalmpl/interpreter/env/GlobalEnvironment.java#L206): qualified type lookup uses the module heap.
- [UserType.java](../../rascal/src/org/rascalmpl/semantics/dynamic/UserType.java#L44): named type lookup and scalar alias expansion.
- [UserType.java](../../rascal/src/org/rascalmpl/semantics/dynamic/UserType.java#L91): parameterized type lookup.
- [ModuleEnvironment.java](../../rascal/src/org/rascalmpl/interpreter/env/ModuleEnvironment.java#L383): import registration and type-store import.
- [ModuleEnvironment.java](../../rascal/src/org/rascalmpl/interpreter/env/ModuleEnvironment.java#L102): imports use a `HashMap`.
- [OverloadedFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java#L411): calls try candidates in enumeration order.
- [TypedVariablePattern.java](../../rascal/src/org/rascalmpl/interpreter/matching/TypedVariablePattern.java#L84): typed matching checks the value's dynamic type.
- [ReifiedTypePattern.java](../../rascal/src/org/rascalmpl/interpreter/matching/ReifiedTypePattern.java#L36): structural type-pattern implementation.

## Native dependency reference integration

Added `tests/module_dependency_reference.rs` in the assigned test scope.
The test target selects 46 existing JVM observations and groups them into eight tests.
It reads all 26 dependency modules from `experiments/reference/modules/deps/`.
Each selected case uses a fresh session and a generated `Main` module with explicit imports.
The host imports replace JVM shell import setup.
The reference command executes inside an exported host function.
The test compares values and error classes with the recorded JVM observations.
It also compares diagnostic sources, offsets, and lengths.
Shell spans move into the generated host body. Dependency spans retain their original offsets.

The supported native subset removes only the `sharedAlternatives` function from the in-memory `UseShared` source.
That function contains an unsupported descendant pattern.
The source fixture on disk remains unchanged.
The test does not call any descendant pattern function.

Selected cases:

| Test group | Cases | Result |
| --- | ---: | --- |
| Diamond initialization and direct function visibility | 5 | Pass |
| Qualified private functions and private globals | 7 | Pass |
| Cyclic functions and initializer order | 3 | Pass |
| Shared ADT identity, typed patterns, and definition context | 4 | Pass |
| Independent ADTs with the same nominal name | 7 | Pass |
| Imported overload dispatch by argument type | 3 | Pass |
| Indirect type imports and qualified type lookup | 13 | Four diagnostic span failures |
| Unrelated loaded modules and isolated type lookup | 4 | Two diagnostic span failures |

Executed `rustfmt --edition 2021 tests/module_dependency_reference.rs`.
Executed `cargo test --test module_dependency_reference` after the source-location adapter correction.
The command exits with code 101: six tests pass and two tests fail.
All 46 selected values and error classes match their JVM observations.
Forty cases also match the checked diagnostic locations or have no diagnostic.
Six cases retain an exact diagnostic span mismatch.
No selected case exposes an incorrect union of unrelated type schemas in this run.

| Case | Diagnostic source | Expected offset, length | Native offset, length |
| --- | --- | --- | --- |
| `mr-type-transitive-adt` | `workspace:///Main.rsc` | 69, 7 | 68, 9 |
| `mr-type-transitive-alias-variable` | `workspace:///Main.rsc` | 76, 9 | 76, 14 |
| `mr-type-transitive-generic-alias-variable` | `workspace:///Main.rsc` | 76, 13 | 76, 21 |
| `mr-type-transitive-adt-variable` | `workspace:///Main.rsc` | 76, 7 | 76, 10 |
| `mr-type-isolated-alias` | `workspace:///deps/TypeIsolated.rsc` | 49, 14 | 49, 24 |
| `mr-type-isolated-adt` | `workspace:///deps/TypeIsolated.rsc` | 210, 12 | 209, 14 |

All six diagnostics have the expected `UndeclaredType` class and the expected source URI.
The native reification errors include `#` and extend beyond the type-name span.
The native local declaration errors include more text than the reference type span.
The tests retain the pinned span expectations for the runtime contributor to correct.

Excluded cases remain separate from failures:

- JVM shell reload behavior differs from the approved host graph rebuild.
- Printed module load errors require a different diagnostic observation path.
- Identical-signature overload ties have no supported portable ordering rule.
- Descendant patterns remain outside this native subset.
- The sidecar does not add Salix host or grammar support.

Changed files for this integration task are only the new test file and this appended report section.
The test uses the exported `ModuleSource` records and `evaluate_workspace_with_interrupt` API.
It adds no runtime interface and changes no runtime file or reference fixture.

### Final native location review

The final `cargo test --test module_dependency_reference` run exits with code 0.
All eight tests pass. The target checks 46 pinned observations.
This result replaces the earlier six-pass, two-failure status for the current shared worktree.
The runtime contributor corrected the type spans separately.
This task changed no runtime files.

The location adapter distinguishes shell diagnostics from dependency diagnostics.
The two isolated-type cases use `workspace:///deps/TypeIsolated.rsc` and its original source body.
They do not use the generated host wrapper's source or offset.
The reference alias span `(49,14)` selects exactly `UnrelatedAlias`.
The reference ADT span `(210,12)` selects exactly `UnrelatedADT`.
The test checks these selected strings explicitly.
It validates each expected span against its source and compares the complete native location.
This comparison includes source URI, offset, length, line, and column positions.

`rustfmt --edition 2021 --check tests/module_dependency_reference.rs` also passes.
The 46-case inventory remains unchanged.
The exclusions and interface statement in the preceding section remain applicable.
