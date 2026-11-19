# Private type reference checks

Status: complete on 2026-11-17. Runtime integration belongs to the main agent.

## Observed semantics

The pinned JVM accepts `private alias` and `private data` declarations in a module.
Private aliases work in local function signatures and bodies.
An importing module can use these types unqualified or qualified with the declaring module name.
The checked generic alias and generic ADT follow the same rule.
These checks establish no type-privacy rejection for the selected forms.

Constructors of the checked private ADTs remain accessible unqualified, module-qualified, and ADT-qualified.
Module-qualified constructors also work as function values.
A private abstract ADT remains accessible as a type. An extending module can add a constructor to it.

Extension retains the checked private aliases and ADTs.
Their names also work with the extending module as qualifier.
An inherited function can call an inherited private helper.

Private functions and variables require a separate rule.
After import, unqualified access to the checked private function and variable returns `UndeclaredVariable`.
Module-qualified access succeeds on this pinned JVM.
After extension, an external unqualified call to the inherited private helper also fails. Its module-qualified call succeeds.
These observations do not justify a blanket change to function or variable visibility.

The Layout-shaped private `Columns` alias works in a function parameter. Access to its `col` field returns `7` in the fixture.
The fixture uses the complete tuple type from the sibling Layout source.

## Generic alias checks

The fixture declares `private alias Bag[&T] = list[&T]` and `Bag[&T] identity(Bag[&T] xs) = xs`.

| Case | Observed result |
| --- | --- |
| `Bag[int] xs = identity([1,2])` with an equality assertion | `true` |
| `PTBase::Bag[str] xs = ["a"]` with an equality assertion | `true` |
| Importing module uses `Bag[int]` in a function signature | Import succeeds. Call returns `[1,2]`. |
| Importing module uses `PTBase::Bag[int]` in a function signature | Import succeeds. Call returns `[1,2]`. |
| Extending module uses inherited `Bag[int]` | Call returns `[1,2]`. |
| External declaration uses `PTExtend::Bag[int]` | Equality assertion returns `true`. |
| `{ Bag[int] xs = ["wrong"]; }` | `UnexpectedType`: `Expected Bag[int], but got list[str]` |

The generic error location is `|test:///repl/generic-alias-wrong-value|(11,14,<1,11>,<1,25>)`.
The error reports a type mismatch. It does not report an inaccessible alias.

## Exact diagnostic locations

All nine expected errors retain their exact JVM messages and locations in [results.json](../../experiments/spacetime-ql/private-types/results.json).
Each message also contains the pinned Rascal error-advice URL. The runner compares that text too.
`${ROOT}` replaces only the absolute checkout prefix in stored paths.
Offsets and lengths below are the JVM's recorded values. They are not recalculated by the runner.

| Case | Error | Exact location |
| --- | --- | --- |
| `alias-does-not-create-value` | `UndeclaredVariable`: `Count` | `\|test:///repl/alias-does-not-create-value\|(0,5,<1,0>,<1,5>)` |
| `alias-wrong-value` | `UnexpectedType`: expected `int`, got `str` | `\|test:///repl/alias-wrong-value\|(8,11,<1,8>,<1,19>)` |
| `generic-alias-wrong-value` | `UnexpectedType`: expected `Bag[int]`, got `list[str]` | `\|test:///repl/generic-alias-wrong-value\|(11,14,<1,11>,<1,25>)` |
| `private-data-wrong-value` | `UnexpectedType`: expected `Hidden`, got `int` | `\|test:///repl/private-data-wrong-value\|(9,5,<1,9>,<1,14>)` |
| `private-function-unqualified` | `UndeclaredVariable`: `helper` | `\|test:///repl/private-function-unqualified\|(0,6,<1,0>,<1,6>)` |
| `private-variable-unqualified` | `UndeclaredVariable`: `secretVariable` | `\|test:///repl/private-variable-unqualified\|(0,14,<1,0>,<1,14>)` |
| `extension-private-helper-unqualified` | `UndeclaredVariable`: `helper` | `\|test:///repl/extension-private-helper-unqualified\|(0,6,<1,0>,<1,6>)` |
| `bad-alias-function-call` | `UnexpectedType`: expected `int`, got `str` | `\|file://${ROOT}/experiments/spacetime-ql/private-types/modules/PTBadAlias.rsc\|(33,38,<3,0>,<3,38>)` |
| `bad-data-function-call` | `UnexpectedType`: expected `Hidden`, got `int` | `\|file://${ROOT}/experiments/spacetime-ql/private-types/modules/PTBadData.rsc\|(32,32,<3,0>,<3,32>)` |

Both incorrect function modules import successfully. Their return-type errors occur when the functions are called.
The last two errors identify the complete function declaration in its source module.
No checked private type use returned `UndeclaredType` or a privacy error.

## Source evidence

Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

- [Declaration.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Declaration.java:41): alias and data interpretation call the type declarator.
- [TypeDeclarationEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TypeDeclarationEvaluator.java:132): constructor declaration does not inspect the declaration visibility.
- [TypeDeclarationEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TypeDeclarationEvaluator.java:238): alias declaration does not inspect visibility.
- [TypeDeclarationEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TypeDeclarationEvaluator.java:344): declaration collection unwraps top-level visibility.
- [UserType.java](../../rascal/src/org/rascalmpl/semantics/dynamic/UserType.java:45): named type lookup resolves aliases and ADTs through the selected environment.

The executable cases establish behavior. The source observations explain it for these paths.

## Executed checks

```sh
python3 experiments/spacetime-ql/private-types/run.py
PYTHONDONTWRITEBYTECODE=1 python3 experiments/spacetime-ql/private-types/run-layout.py
```

The first command passes 42 observations: 33 successful results and nine expected errors.
It compares complete results, including exact error classes, messages, and source locations.
`--record` captured the expectations and then verified them in a second JVM run.
The normal command passed again after recording.
Each scenario starts with a fresh evaluator. Commands within that scenario share its imported modules.
Only ordered tuples, lists, scalars, and semantic equality assertions serve as success observations.

The Layout command passes its import and all three supplied comparisons:

```rascal
columnLayout({<0,false,1>,<1,false,2>},(),{0,1,2}) == (0:0,1:1,2:2);
laneLayout({0,1,2},{<0,false,1>,<0,true,2>},()) == (0:<0,0>,1:<1,0>,2:<0,1>);
skeletonPositions({0},{},()) == {<"0",0,0>};
```

All three return `true`. The comparisons use Rascal map and relation equality.
The second probe source path is `/home/jbdod/CWI/spacetime/src/main/rascal`.
`--source-root` can select the same sibling source at a different location.
The original `@memo=maximumSize(16)` annotation remains present.
The recorded Layout hash is identical before and after execution.

Both runners use the existing `experiments/reference/build/ReferenceProbe.class` and pinned `rascal/target/classes`.
No Java compilation, reference rebuild, runtime test, or reference source edit was performed.
The environment records contain the Java version, class hashes, source hashes, command, and revision as applicable.

## Changed files

All experiment files are under `experiments/spacetime-ql/private-types/`:

- `run.py`, `cases.json`, `results.json`, `observations.json`, and `environment.json`.
- `modules/PTBase.rsc`: private aliases, private ADTs, an abstract ADT, local functions, and visibility controls.
- `modules/PTImport.rsc` and `modules/PTQualified.rsc`: unqualified and qualified uses in importing modules.
- `modules/PTExtend.rsc`: inherited types, helper access, and abstract ADT extension.
- `modules/PTBadAlias.rsc` and `modules/PTBadData.rsc`: deferred return-type errors with module source locations.
- `run-layout.py`, `layout-cases.json`, `layout-results.json`, and `layout-environment.json`.
- `docs/tasks/PRIVATE_TYPES_REFERENCE.md`: this report, outside the experiment directory.

## Interfaces and unresolved issues

No runtime interface or architecture changed. The main agent can use the recorded commands as comparison cases.
Runtime and Wasm tests remain the main agent's task.
These checks do not establish general re-export, collision, reload, or cyclic-module behavior.
The three Layout calls do not establish complete SpaceTime execution.
Project resource IO is outside this bounded task.

Coordinator review: the saved fixtures and reference source were reviewed. Native and Wasm pass all 42 value/error-class comparisons. The four undeclared-variable spans match. Five type-mismatch spans differ; [the integration report](../PRIVATE_TYPES.md) records them. All three Layout comparisons also pass in native Rust and Wasm with the approved memo adaptation. No runtime IO interface was added.
