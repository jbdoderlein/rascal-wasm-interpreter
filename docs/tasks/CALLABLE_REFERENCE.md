# Callable reference probes

Date: 2026-11-09.
Status: complete for the requested JVM scope.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The reference worktree was clean at execution.

The checks use the existing compiled `ReferenceProbe` and `rascal/target/classes`.
The supplementary Java probe uses `ReferenceProbe.evaluator` to inspect overload hashing.
Both probes check the evaluator class origin.
The task did not change the runtime, reference submodules, adapter, or native tests.

Run this exact command from the repository root:

```sh
python3 experiments/reference/callable-run.py
```

The runner executed 117 harness observations and 14 Java checks.
All 131 checks matched the saved expectations.
The harness counts include setup commands and three expected language errors.
The runner also checked the complete messages and source locations for those errors.
No saved case retains a speculative expected value.

The two harness commands are:

```sh
java -Xmx2g -cp "experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" ReferenceProbe experiments/reference/callable-cases.json experiments/reference/callable-modules experiments/reference/callable-results.json rascal/target/classes experiments/salix-encoding
java -Xmx2g -cp "experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" ReferenceProbe experiments/reference/callable-cache-cases.json experiments/reference/callable-modules experiments/reference/callable-cache-results.json rascal/target/classes experiments/salix-encoding
```

The Java hash commands are:

```sh
javac --release 11 -cp "experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" -d experiments/reference/callable-build experiments/reference/callable-hash-probe.java
java -Xmx2g -cp "experiments/reference/callable-build:experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" CallableHashProbe unused experiments/reference/callable-modules unused rascal/target/classes experiments/salix-encoding
```

The runner removes its generated Java class after execution.
It does not rebuild the reference or the shared harness.
[The environment file](../../experiments/reference/callable-environment.json) records the expanded argument arrays, JVM version, hashes, counts, and harness output.

Direct equality and collection equality have different rules.
The table summarizes the main cases.
“Collection equal” covers `[a]==[b]`, `{a}=={b}`, `(a:1)==(b:1)`, and map lookup through callable-containing keys.
The cases also check list, set, and map values as outer map keys.

| Values `a` and `b` | Direct `a==b` | Collection equal |
| --- | --- | --- |
| Repeated retrieval of one named singleton function | true | true |
| Alias of one anonymous closure | true | true |
| Separate anonymous expressions, same code and defining scope | false | true |
| Separate expressions, different structural code | false | false |
| Returned closures from separate calls, same captured value | false | false |
| Returned closures from separate calls, different captured values | false | false |
| Returned closures from separate calls, no captured variables | false | false |
| Returned named functions from separate calls | false | false |
| Two equal closure expressions returned from one defining scope | false | true |
| Repeated retrieval of one named overload group | true | false |
| New overload wrappers, same alternatives in the same order | true | false |
| New overload wrappers, reversed primary alternatives | false | false |
| New overload wrappers, reversed default alternatives | false | false |
| Primary plus default, reversed composition order | true | false |
| Alias of one overload wrapper | true | true |
| Repeated retrieval of one constructor function | true | true |
| Different constructor functions | false | false |
| Constructor function versus equivalent anonymous wrapper | false | false |
| Equal constructed values | true | true |
| Callable versus selected noncallable values | false | false |

`AbstractFunction.equals(Object)` requires the same Java class, the same defining environment object, and equal ASTs.
Its hash uses the AST, without the environment.
See [AbstractFunction.java:594](../../rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java#L594).
Direct anonymous and named singleton comparison uses object identity.
See [RascalFunction.java:483](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java#L483).
Source locations do not enter the generated closure AST equality.
See [Expression.java:1164](../../rascal/src/org/rascalmpl/ast/Expression.java#L1164).

Separate block commands create separate defining scopes in the harness.
Their closures remain unequal as collection keys, even when their text matches.
This observation does not establish that source URI differences cause inequality.
The same-scope probes use separate expressions at different offsets in one command.

The syntax cases give these results for collection equality:

| Syntax difference | Equal |
| --- | --- |
| Whitespace | true |
| Comments | true |
| `1` versus `01` | false |
| `16` versus `0x10` | false |
| `0x0a` versus `0x0A` | false |
| `0xA` versus `0x0A` | false |
| `"a"` versus `"\u0061"` | false |
| `"\n"` versus `"\u000a"` | false |
| `n` versus `(n)` | false |
| Parameter `n` versus escaped parameter `\n` | true |
| Reference `n` versus escaped reference `\n` | true |
| Implicit `(){return;}` versus explicit `void(){return;}` | false |
| Two implicit void closures | true |
| Two explicit void closures | true |
| Void body `0;` versus body `return;` | false |

The integer and string cases also execute the closures.
The selected different spellings produce equal return values but unequal closure structures.
Do not replace literal spelling with the evaluated literal value in a structural key.

The grammar permits identifier escapes at `Name` nodes.
See [Rascal.rsc:153](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L153).
The dynamic name constructor removes backslashes before AST comparison.
See [Name.java:12](../../rascal/src/org/rascalmpl/semantics/dynamic/Name.java#L12).
Thus, a key that preserves identifier escape spelling differs from upstream behavior.
The lexical integer and string AST nodes retain their spelling.
See [DecimalIntegerLiteral.java:30](../../rascal/src/org/rascalmpl/ast/DecimalIntegerLiteral.java#L30), [HexIntegerLiteral.java:30](../../rascal/src/org/rascalmpl/ast/HexIntegerLiteral.java#L30), and [StringConstant.java:30](../../rascal/src/org/rascalmpl/ast/StringConstant.java#L30).
Bracket expressions remain AST nodes.
Implicit void closures and explicit typed closures use different AST classes.
See [Expression.java:915](../../rascal/src/org/rascalmpl/ast/Expression.java#L915) and [Expression.java:6864](../../rascal/src/org/rascalmpl/ast/Expression.java#L6864).

Static types also change direct comparison.
The following table uses aliases of the same callable object.
Bindings `a` and `b` have function types.
Bindings `va` and `vb` have declared type `value`.
The result is the same for anonymous closures, named singleton functions, overload wrappers, and constructor functions.

| Expression | Result |
| --- | --- |
| `a==b` | true |
| `a!=b` | true |
| `va==vb` | true |
| `va!=vb` | false |
| `a==vb` | false |
| `va==b` | false |
| `a!=vb` | true |
| `va!=b` | true |

Separate anonymous objects with equal structure give `false` for both function-typed and value-typed `==`.
Reversed overload groups also give `false` for both direct forms.
Their `!=` results are `true`.

`Result.nonEquals` returns `true` by default.
The callable classes do not override it.
See [Result.java:311](../../rascal/src/org/rascalmpl/interpreter/result/Result.java#L311).
`ValueResult.nonEquals` negates its equality result instead.
Its value/value equality reconstructs the runtime result types.
See [ValueResult.java:39](../../rascal/src/org/rascalmpl/interpreter/result/ValueResult.java#L39) and [ValueResult.java:132](../../rascal/src/org/rascalmpl/interpreter/result/ValueResult.java#L132).
Mixed function/value equality reaches default false methods in [Result.java:671](../../rascal/src/org/rascalmpl/interpreter/result/Result.java#L671).

The overload Java probe confirms the hash inconsistency directly.
`OverloadedFunction.equals(Object)` compares each candidate partition with unordered `containsAll` checks.
Direct Rascal equality compares the candidate lists in order.
See [OverloadedFunction.java:481](../../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java#L481) and [OverloadedFunction.java:518](../../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java#L518).
Reflection reports `java.lang.Object` as the declaring class of `hashCode`.
Separate wrappers had different identity hashes in the executed process.

For the reversed wrappers, Java equality and list membership returned true.
List equality, set membership, and map key lookup returned false.
Separate wrappers with the same candidate order also failed list equality.
Aliases of one wrapper passed list equality and map key lookup.
Map updates retained two entries for separate reversed wrappers.
This behavior also occurred with list, set, and map values as outer keys.
Map updates merged equal same-scope anonymous closures into one key instead.

Object identity hashes can collide.
The saved results describe the bounded process and do not define portable hash values.
This task does not select an unsupported-operation policy for the Rust runtime.
Such a policy remains separate from these observed JVM results.

Constructor functions compare their interned constructor types, independent of their defining environment and defaults.
See [ConstructorFunction.java:284](../../rascal/src/org/rascalmpl/interpreter/result/ConstructorFunction.java#L284).
The module probes confirm these distinctions:

- Equal constructor declarations in different modules compare equal as functions and collection keys.
- Different keyword defaults do not change equality.
- Different positional field labels change equality.
- Different ADT names change equality.
- Equal generic declarations compare equal across modules.
- Different generic parameter names change equality.
- Different positional labels in generic declarations change equality.

After both default-bearing declarations load, both qualified constructed values report keyword default `2`.
The reference shares the constructor type and uses the later default in this session.
This result does not establish independent default storage for each module.

The cache suite imports `experiments/salix-encoding/SalixEncoding.rsc` directly.
The runner checks its extraction against pinned Salix Core in memory.
It does not execute `prepare.py` or write the adapter.
The exact sequence from `tests/callable_equality.rs` confirms these results:

- Repeated `partial(add,3)` calls return the same cached closure.
- `partial(add,4)` returns a different closure with the expected result.
- Another app receives a different closure for the same partial arguments.
- Switching back restores both original cached closures.
- A map key remains available after a captured binding changes.
- The retained closure reads the updated captured value.

Two expectations in the native test initially inspected for this task differed from the JVM.
`first==same` returns false for separate anonymous objects with equal code.
`1!=first` raises `UnsupportedOperation`, while `first!=1` returns true.
The cache fixture records the native expected values as supplementary metadata.
The JVM results remain the executable expectations.
The coordinating agent later reported corrections to the native tests and runtime.
This task did not execute that native suite.
The coordinating agent also reported an explicit unsupported error for overloaded collection operations.
That runtime policy is outside these JVM results.

Direct membership with a function-typed left operand raises `UnsupportedOperation` for lists and sets.
The successful membership probes use a `value` binding as the left operand.
They do not change the callable value stored in the collection.
The JSON preserves the exact errors and locations for the unsupported typed cases.
The runner checks them after the unchanged harness checks their exception classes.

Changed files:

- `experiments/reference/callable-cases.json` and `callable-results.json`: 78 observations.
- `experiments/reference/callable-cache-cases.json` and `callable-cache-results.json`: 39 observations, including the adapter sequence.
- `experiments/reference/callable-hash-probe.java` and `callable-hash-results.json`: 14 Java checks.
- `experiments/reference/callable-run.py` and `callable-environment.json`: reusable execution and provenance.
- `experiments/reference/callable-modules/callable/{CtorA,CtorB,CtorLabel,CtorAdt,CtorParam}.rsc`: constructor fixtures.
- `docs/tasks/CALLABLE_REFERENCE.md`: this report.

Interface changes: none.
The fixtures use the existing harness schema.
The runner checks supplementary diagnostic metadata that the harness ignores.
No Rust, Wasm, or browser support claim follows from these JVM checks.
The coordinating agent must review the observations before runtime integration.

Coordinator review: one additional observation checks a declared `value` on the right of inequality against scalar and collection values. It returns seven `true` results. The coordinator reran the complete runner: 78 callable observations, 39 cache observations, and 14 Java checks matched. This check preserves declared-value dispatch for the right operand.
