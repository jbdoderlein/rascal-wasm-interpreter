# Field reference

Executed: 2026-11-07. Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

The [cases](../experiments/reference/field-cases.json) and [results](../experiments/reference/field-results.json) contain 50 ordered JVM observations.
The snapshots were validated together. Each file used atomic replacement before this report was written.
The snapshots record reference behavior. Runtime integration follows confirmed decision D9.

The suite has 27 successful values, 22 language errors, and one observer-only host error.
All 49 eligible commands matched the unchanged compiled ReferenceProbe.
Two complete JShell executions matched all 50 observations, including error messages and result types.
The checks matched all 22 structured error spans and all five Rascal exception values.
The reference replay is separate from the implementation checks below.

Tuple type visibility is explicit in the first seven cases:

| Cases, without the `fld-` prefix | Pinned observation |
| --- | --- |
| `tuple-inferred` | After `q=p`, both `q.x` and `q.s` remain accessible. The result has static type `tuple[int x,str s]` and runtime type `tuple[int,str]`. |
| `tuple-widened`, `tuple-broad-parameter`, `tuple-broad-return` | A local binding, parameter, or return declared as `value` rejects field access with UnsupportedOperation. |
| `tuple-renamed`, `tuple-old-label` | A typed declaration changes visible labels from `x,s` to `n,text`. Equality remains true. The old label raises UndeclaredField. |
| `tuple-function-boundaries` | Named parameter and return types supply their declared labels. The result is `<1,1,1>`. |

Visible tuple labels therefore cannot be recovered from the runtime tuple type alone in these cases.
[Declarator.java:60](../rascal/src/org/rascalmpl/semantics/dynamic/Declarator.java#L60) retains the declared type with the initializer value.
[TupleResult.java:123](../rascal/src/org/rascalmpl/interpreter/result/TupleResult.java#L123) reads labels from the static type.
[ResultFactory.java:43](../rascal/src/org/rascalmpl/interpreter/result/ResultFactory.java#L43) selects operations through the declared type.
[RascalFunction.java:460](../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java#L460) returns the declared return type with the result value.
These reference mechanisms supply the semantic basis for D9.

The remaining field cases retain these distinctions:

| Cases or group | Pinned observation |
| --- | --- |
| `tuple-alias-declare`, `tuple-alias-fields` | A nonparameterized alias retains field access, immutable update, and field assignment. The previous value remains unchanged. |
| `tuple-update-broad-field` | `tuple[value v] p=<1>; p[v=2]` raises UnexpectedType: “Expected value, but got int”. |
| `tuple-update-broad-replacement` | `tuple[int v] p=<1>; value x=2; p[v=x]` succeeds. The closure returns `<2>` with static type `value`. |
| `tuple-projection-single` | Single numeric and named selections return the selected scalar. |
| `tuple-projection-multiple` | Numeric and named selections preserve the applicable labels through inferred assignment. |
| `tuple-projection-repeated` | Both `<x,x>` and `<0,0>` return `<1,1>`. Neither result has label `x`. |
| `tuple-immutable-assign`, `adt-immutable-update`, `adt-nested-index-assign` | Field, nested collection, and positional index assignments preserve previous values. Maps and sets use Rascal `==`. |
| `tuple-missing-read`, `tuple-missing-default` | An unknown tuple field raises UndeclaredField, including through binary fallback. |
| `tuple-definedness` | A present tuple field is defined. `has` returns false for an unknown label. A present field skips an undeclared fallback. |
| `adt-reads-predicates`, `adt-definedness-defaults` | Constructor `is`, `has`, field definedness, and fallback retain constructor-specific results. Unknown constructor names give false for `is`. |
| `scalar-is`, `scalar-has` | `1 is leaf` and `true has n` raise UnsupportedOperation. They do not return false. |

The reversed tuple update check is a known JVM defect observation.
Both cases carry `referenceIssue: "reversed-tuple-update-subtype-check"`.
Their closures return `value`, so a narrow return type does not mask the update result.
[TupleResult.java:150](../rascal/src/org/rascalmpl/interpreter/result/TupleResult.java#L150) checks `fieldType.isSubtypeOf(replacementType)`.
[ConstructorResult.java:259](../rascal/src/org/rascalmpl/interpreter/result/ConstructorResult.java#L259) checks the opposite direction.
The snapshots preserve this difference. They do not silently correct the JVM result.
Projection and definedness evidence is in [TupleResult.java:51](../rascal/src/org/rascalmpl/interpreter/result/TupleResult.java#L51).
Selected upstream tests are [Tuples.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Tuples.rsc), [IsDefined.rsc:139](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/IsDefined.rsc#L139), and [Assignment.rsc:21](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Assignment.rsc#L21).
These upstream files supplied source evidence. Their complete test suites were not executed in this task.

ADT errors depend on the operation:

| Operation | Field on another constructor: `n` on `empty()` | Completely undeclared field: `absent` |
| --- | --- | --- |
| Direct read | Throw containing `NoSuchField("n")` | Static UndeclaredField |
| Immutable update | Throw containing `NoSuchField("n")` | Throw containing `NoSuchField("absent")` |
| Definedness and fallback | false and fallback 8 | false and fallback 9 |

Direct assignment to `p.n` when `p=empty()` raises UndeclaredField.
Assignment of a string to `leaf(1).n` raises UnexpectedType.
[ConstructorResult.java:99](../rascal/src/org/rascalmpl/interpreter/result/ConstructorResult.java#L99) distinguishes reads from updates.
[Assignable.java:269](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L269) implements constructor field assignment separately.

`data-forward`, `data-define`, and `data-extend` establish forward declaration and later extension in one session.
Exact redeclaration of `leaf(int n)` succeeds.
The failed extension declares `before(int b)` before `bad(Missing m)` raises UndeclaredType.
The next command returns `<6,false,false,1,2>`: `before` remains callable, while `bad` and `after` remain absent.
The selected declaration is therefore not atomic.
[TypeDeclarationEvaluator.java:155](../rascal/src/org/rascalmpl/interpreter/TypeDeclarationEvaluator.java#L155) processes variants in sequence.
This observation does not establish module import or general redeclaration behavior.

Destructuring success covers swapping, repeated targets, nested tuples, and nested constructors.
Tuple destructuring returns `<<2,1>,4,6,5,7>` for those selected operations.
A later tuple child failure leaves session state `<8,0,"old">`.
A later constructor child failure leaves `<10,0,"old">`.
Both failures are UnexpectedType. Their messages identify the reconstructed parent tuple type.
Tuple arity mismatch also raises UnexpectedType.
Constructor name and arity mismatches throw `NameMismatch("leaf","duo")` and `ArityMismatch(2,1)`.
A scalar constructor RHS raises UnexpectedType, with expected type `node`.
The compound case returns `<1,2,3,"new">`: tuple and constructor `+=` assign RHS children directly.
[Assignable.java:124](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L124) and [Assignable.java:940](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L940) use a new default operator for each child.
They do not apply the outer compound operator component by component.

`tuple-destructure-widened` is separate as `category: "reference-issue"` and `observerOnly: true`.
A tuple RHS declared as `value` raises `io.usethesource.vallang.exceptions.IllegalOperationException` with message “Operation getFieldType not allowed on value”.
Only the Throwable replay checks this case. It specifies no substitute language error.
Its `languageError`, `expectedLanguageError`, and structured locations are null.
`observerCurrentAST` records observation context, not an error location.

Cases expose `expectedLanguageError` and `sourceLocation` aliases.
Results preserve Java classes, raw messages, `rawJavaThrow`, separate `exceptionValue`, and available source locations.
All five Rascal throws retain `error: "Throw"` and `rawJavaThrow: true`.
All 22 structured spans include exact URI, offset, length, line, column, and expected source text.
Examples include receiver `empty()`, replacement `2`, target `p.n`, and missing type `Missing`.
All selected span cases use one ASCII line. Unicode and multiline spans remain outside this suite.

The checks reused Corretto OpenJDK 11.0.33+10-LTS, the existing classpath, and `rascal/target/classes`.
The unchanged probe's evaluator-origin guard passed.
It verifies the class directory, not correspondence between every source file and compiled class.

| Reused input | SHA-256 |
| --- | --- |
| ReferenceProbe.java | 5dbc399dd4bcceed707addbceba6c040c7381feaacb17f26092172cb6f93b305 |
| build/ReferenceProbe.class | a2e7a30ee31b190f354b19befd6a959b50e9273b5a5b5e9b09b30935bcdf58fd |
| build/classpath.txt | 29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801 |
| vallang-1.1.1.jar | 0788ac4f9f521c87ff8ba0a3d05ca28cf667ea1a0347c95d424081533e4b517b |

ReferenceProbe received the 49 cases without `observerOnly` in their original order.
JShell called its existing evaluator factory through reflection and caught Java Throwable outside Rascal source.
Both replay executions obeyed `freshSession`: true creates an evaluator, false retains the current evaluator after success or failure.
There are 20 explicit fresh sessions. Ordered continuation is essential for aliases, declarations, and partial assignment observations.
The replay recorded `getStaticType()`, `getValue().getType()`, Throw exception values, and structured error locations.
No executable case uses a catch statement to replace an error with a value.

Generic ADTs, keyword defaults, node constructors, matching search, full redeclaration rules, and host-error diagnostic locations remain outside the established evidence.

## Implementation status

Implemented and checked: 2026-11-08.

The evaluator retains a value and its Rascal type for each expression result.
Bindings, function boundaries, containers, projection, and assignment preserve the applicable static types.
The existing scope owner and collector remain in use.

Native Rust and production Wasm match all 49 language value/error targets and all 22 recorded error locations.
The observer-only JVM host failure produces an explicit `UnsupportedOperation` diagnostic.
That check is separate from the 49 semantic matches.
The reversed tuple-update subtype check remains consistent with the pinned JVM.

Native tests also check closure retention through constructor fields and interruption during typed tuple field updates.
Chromium checks positional ADT fields, immutable and nested updates, tuple labels, predicates, projections, and destructuring.

### Intermediate type checks

The [typed-result cases](../experiments/reference/typed-result-cases.json) and [observations](../experiments/reference/typed-result-results.json) contain 23 further comparisons with the same pinned JVM.
All 23 value/error-kind targets pass in native Rust and production Wasm.
These checks validate source identity and bounds. They do not establish exact JVM span parity for this additional suite.

A binding declared as `value` does not acquire operations from its runtime contents.
The cases check arithmetic, calls, enumeration, slicing, splicing, conditions, indexes, and ranges.
An empty `list[value]` splice still contributes its element type.
Container operations retain tuple labels according to the pinned type operations.
Different ADTs join to `node`. Constructor indexing returns static type `value`, while named field reads retain the declared field type.
The function subtype and join rules in `src/types.rs` follow vallang 1.1.1, which the pinned reference uses.

To repeat these additional reference checks, run this command from the repository root.
It reuses the compiled reference and writes fresh observations to a temporary directory.

```sh
python3 - <<'PYTHON'
import json
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
here = root / 'experiments/reference'
classpath = ':'.join([str(here / 'build'), str(root / 'rascal/target/classes'), (here / 'build/classpath.txt').read_text().strip()])
with tempfile.TemporaryDirectory(prefix='rascal-types-') as directory:
    outputs = Path(directory) / 'results.json'
    subprocess.run(['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(here / 'typed-result-cases.json'), str(here / 'modules'), str(outputs), str(root / 'rascal/target/classes'), str(root / 'examples')], check=True, timeout=180)
    observed = json.loads(outputs.read_text())
    assert len(observed) == 23
    assert all(case['passed'] for case in observed)
    print('23/23 typed-result reference comparisons passed.')
PYTHON
```
Run `cargo test --locked --test fields --test typed_results` for the native comparisons.
Run `node scripts/repl-wasm-smoke.cjs` after the production build for the Wasm comparisons.
Generic ADTs, keyword fields, general node construction, matching search, and general module execution remain unsupported.

## Repeat the eligible harness checks

Run this command from the repository root. It reuses the existing compiled reference.
The observer-only host error and extra type/span replay remain recorded observations.
This command repeats the 49 ordinary harness comparisons.

```sh
python3 - <<'PYTHON'
import json
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
here = root / 'experiments/reference'
cases = json.loads((here / 'field-cases.json').read_text())
eligible = [case for case in cases if not case.get('observerOnly')]
classpath = ':'.join([str(here / 'build'), str(root / 'rascal/target/classes'), (here / 'build/classpath.txt').read_text().strip()])
with tempfile.TemporaryDirectory(prefix='rascal-fields-') as directory:
    directory = Path(directory)
    inputs, outputs = directory / 'cases.json', directory / 'results.json'
    inputs.write_text(json.dumps(eligible))
    subprocess.run(['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(inputs), str(here / 'modules'), str(outputs), str(root / 'rascal/target/classes'), str(root / 'examples')], check=True, timeout=180)
    observed = json.loads(outputs.read_text())
    assert len(observed) == 49
    assert all(case['passed'] for case in observed)
    print('49/49 eligible field reference comparisons passed.')
PYTHON
```
