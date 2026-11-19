# Core matching reference

Executed: 2026-11-08.
Reference: `92135ec11c531a9d92697ba4ea158f16a496d119`.

All 122 ordered JVM commands pass their recorded expectations.
These checks establish reference behavior. They do not test the Rust evaluator.

Inputs: [matching-cases.json](../experiments/reference/matching-cases.json).
Results: [matching-results.json](../experiments/reference/matching-results.json).
The results retain raw values, messages, and locations.
They also contain 35 structured error spans and two checked exception kinds.

## Scope and binding facts

A REPL expression command creates a temporary environment and restores the previous environment when it returns.
This also occurs when evaluation raises an exception.
Evidence: [Command.java:55](../rascal/src/org/rascalmpl/semantics/dynamic/Command.java#L55).
A block can retain a partial binding until that block ends.
Do not infer block behavior from a subsequent REPL command.

| Cases, without the `match-` prefix | Verified result |
| --- | --- |
| `top-success`, `top-success-read` | `<x,2> := <1,2>` returns `true`. The next `x;` raises `UndeclaredVariable`. |
| `top-failure`, `top-failure-read` | `<x,2> := <1,3>` returns `false`. The next `x;` raises `UndeclaredVariable`. |
| `failed-guard-inline` | `{ bool result = (<int x,2> := <1,3>); x; }` returns `1`. The failed tuple retains its first binding inside the block. |
| `and-failed-partial`, `and-failed-partial-read` | `<int x,2> := <1,3> && true` returns `false`. The next command cannot read `x`. |
| `and-failed-guard`, `and-failed-guard-read` | `int x := 1 && false` returns `false`. The next command cannot read `x`. |
| `existing-declare`, `existing-pin`, `existing-pin-read` | With `int x = 9`, untyped `x := 1` returns `false`. The stored value remains `9`. |
| `existing-typed`, `existing-typed-read` | Typed `int x := 1` returns `true`. The next command still reads the existing value `9`. |
| `uninitialized-*` | After `int x`, untyped `x := 7` returns `true`. The next command still raises `UninitializedVariable`. |
| `typed-repeat-value` | `<int x,int x> := <1,2> && x == 2` returns `true`. A repeated typed name replaces the earlier binding. |
| `typed-repeat-different-value` | `<int x,str x> := <1,"a"> && x == "a"` returns `true`. This does not raise a redeclaration error. |
| `or-binding-inline` | `((int x := 1) || false) && x == 1` returns `true`. The outer conjunction can read the binding. |
| `or-binding`, `or-binding-read` | `(int x := 1) || false` returns `true`. The next command cannot read `x`. |
| `negative-bind-inline` | `(<x,2> !:= <1,3>) && x == 1` returns `true`. A negative match can expose a partial binding. |
| `not-bind-inline` | `!(<x,2> := <1,3>) && x == 1` raises `UndeclaredVariable`. Boolean negation removes its inner binding. |
| `if-success`, `if-success-read`, `if-body-read` | The condition binding is available in the body. Neither condition nor body declarations survive the statement. |
| `if-failure`, `if-failure-read` | A failed condition does not expose its partial binding to the next command. |
| `error-guard-throw`, `guard-throw-read` | A guard raises `ArithmeticException`. The next command cannot read the pattern binding. |

Untyped names bind when no initialized binding exists. Otherwise, they check the existing value.
Evidence: [QualifiedNamePattern.java:104](../rascal/src/org/rascalmpl/interpreter/matching/QualifiedNamePattern.java#L104).
Typed patterns store their declared type in the current environment.
Evidence: [TypedVariablePattern.java:140](../rascal/src/org/rascalmpl/interpreter/matching/TypedVariablePattern.java#L140).
The storage method replaces the environment entry after its declaration attempt.
Evidence: [Environment.java:706](../rascal/src/org/rascalmpl/interpreter/env/Environment.java#L706).

## Declaration initializer follow-up

The six added commands separate declaration initializers from standalone expression statements.
The fixtures include the two later set-name and live-pin checks below.

| Case, without the `match-` prefix | Fresh session | Command | Verified result |
| --- | --- | --- | --- |
| `initializer-new-binding` | true | `bool b = (int n := 3);` | `true` |
| `initializer-new-read` | false | `n;` | `3` |
| `initializer-bool-read` | false | `b;` | `true` |
| `initializer-existing-shadow` | false | `bool b = (int x := 1);` | `true` |
| `initializer-existing-read` | false | `x;` | `1` |
| `block-expression-statement` | true | `{ int x := 3; x; }` | `UndeclaredVariable` at the second statement |

The existing-root sequence reuses the session from `existing-declare` through `existing-typed-read`.
That sequence leaves root `x` at `9` before `initializer-existing-shadow`.
The initializer replaces root `x` with `1`. It does not merely create a temporary shadow.
The two new commands occur immediately after `existing-typed-read` in the fixtures.
The other four commands occur at the end.

A declaration initializer can retain a new matching binding in the declaration environment.
The new-binding sequence retains both `n` and `b` across later commands.
Declaration commands do not create the temporary expression environment.
Evidence: [Command.java:29](../rascal/src/org/rascalmpl/semantics/dynamic/Command.java#L29).

A standalone expression statement creates and restores its own environment, including inside a block.
Thus `{ int x := 3; x; }` fails, although a declaration initializer can retain its partial binding in a block.
Evidence: [Statement.java:372](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java#L372).
These observations do not support one temporary environment rule for all command kinds.

## Repeated set names and live pins

The two cases use fresh sessions. The later quantifier checks complete the fixtures.

`typed-set-repeat` checks `{int x,int x} := {1,2};`.
It raises `RedeclaredVariable` at offset `0`, length `13`, over the set pattern.
This differs from the tuple case, where a repeated typed name replaces the earlier binding.
The set matcher explicitly rejects a repeated typed name during initialization.
Evidence: [SetPattern.java:250](../rascal/src/org/rascalmpl/interpreter/matching/SetPattern.java#L250).
Do not apply tuple replacement behavior to set patterns.

`live-pin-after-guard` checks this command:

```rascal
{
  int pin = 1;
  bool tick() { pin = 2; return true; }
  [<a,b> | [*int a,pin,*int b] := [1,2], tick()];
}
// [<[],[2]>,<[1],[]>]
```

The first solution matches `pin == 1`. The guard then changes `pin` to `2`.
The resumed matcher accepts the second element with the new value.
The pin value is not fixed at pattern initialization.
`QualifiedNamePattern.next()` reads the current environment binding before its equality check.
Evidence: [QualifiedNamePattern.java:125](../rascal/src/org/rascalmpl/interpreter/matching/QualifiedNamePattern.java#L125)
and [QualifiedNamePattern.java:153](../rascal/src/org/rascalmpl/interpreter/matching/QualifiedNamePattern.java#L153).
This check establishes live lookup for this list pattern. It does not establish lookup behavior for every pattern kind.

The case metadata for `guard-throw-sideeffects` remains unchanged.
Its `implementationStatus` is `unsupported`, and its `expectedNativeError` is `UnsupportedSyntax`.
The JVM result remains a successful reference observation.

## Search and side effects

`exercise-enumeration` checks the exact ordered partitions of `[1,2]`:

```rascal
[<prefix, suffix> | [*int prefix, *int suffix] := [1,2]]
// [<[],[1,2]>, <[1],[2]>, <[1,2],[]>]
```

`list-three-splices` checks all three partitions of one element between three splices.
Other cases check prefix, suffix, empty, and repeated splices.
`set-permutations` checks both ordered pairs from `{1,2}`.
`set-partitions` checks all four partitions between two set splices.
The checks compare sets by Rascal equality. They do not compare set display order.

`and-backtrack` rejects the first list partition and accepts a later partition.
`if-comma` does the same through comma-separated conditions.
`list-generator`, `set-generator`, and `nested-generators` check pattern enumeration and later filters.
Evidence: [AndResult.java:43](../rascal/src/org/rascalmpl/interpreter/matching/AndResult.java#L43),
[ListPattern.java:458](../rascal/src/org/rascalmpl/interpreter/matching/ListPattern.java#L458),
and [Statement.java:624](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java#L624).

`mutation-*` defines a guard that increments an existing counter.
The third attempt succeeds. The counter remains `3` after the command.
`guard-throw-sideeffects` catches a thrown string and reads the incremented counter as `1`.
Failed attempts and guard exceptions do not restore these variable mutations.

Both `closure-solutions` and `closure-generators` return `[3,3,3]` when they call the stored closures after enumeration.
The stored closures observe the final binding. These cases do not establish a fresh binding for each solution.

## Negative matching and boolean operators

The source implements `!:=` by negating each matcher `next()` result.
It does not implement a separate search for the absence of all positive solutions.
Evidence: [MatchResult.java:73](../rascal/src/org/rascalmpl/interpreter/matching/MatchResult.java#L73).

The following observations constrain that source rule:

- `negative-list-value` returns `false` for `[1,*int rest] !:= [1,2]`.
- `negative-list-enumeration` returns `[]` for `[1 | [*int a,2,*int b] !:= [1,2,3]]`.
- `negative-list-no-match` returns `[1]` when the fixed element is `9`.
- `negative-splits` returns `[]` for the two-splice pattern over `[1,2]`.
- `negative-set-permutations` returns `[]` for the two-variable set pattern over `{1,2}`.
- `negative-mixed-solutions` checks both comprehension and value contexts over `[1,"a"]`. Positive enumeration returns `[1]`. Negative enumeration returns `[]`. The negative value is `false`.
- `negative-list-first`, `not-list-first`, and `positive-list-first` return `false`, `false`, and `true`, respectively.

These list and set cases do not distinguish pointwise negation from absence of any solution.
The pointwise rule comes from source inspection. Do not invent an additional observed result.
The partial-binding case distinguishes `!:=` from boolean negation.
Boolean negation creates and restores an environment around its `next()` call.
Evidence: [NotResult.java:59](../rascal/src/org/rascalmpl/interpreter/matching/NotResult.java#L59).

Value evaluation calls only the first boolean `next()` result.
Evidence: [Expression.java:3015](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L3015).
A matcher can search internally before it returns that result.
Do not replace this call with a general loop over all boolean results.

`or-lazy`, `and-lazy`, and `implies-lazy` avoid division by zero.
`equiv-eager` raises `ArithmeticException` from its right operand, even with a false left operand.
Evidence: [OrResult.java:68](../rascal/src/org/rascalmpl/interpreter/matching/OrResult.java#L68)
and [EquivalenceResult.java:44](../rascal/src/org/rascalmpl/interpreter/matching/EquivalenceResult.java#L44).

## Final quantifier follow-up

Four independent cases use `freshSession: true`. The fixtures are frozen after these checks.

| Case, without the `match-` prefix | Command | Verified result |
| --- | --- | --- |
| `all-last-split` | `all([*int a,*int b] := [1,2] && a == [1,2]);` | `false` |
| `all-first-split` | `all([*int a,*int b] := [1,2] && a == []);` | `false` |
| `any-negative-final-bindings` | `{ bool r=any([*int a,*int b] !:= [1,2]); <r,a,b>; }` | `<false,[],[1,2]>` |
| `negative-value-first-bindings` | `{ bool r=([*int a,*int b] !:= [1,2]); <r,a,b>; }` | `<false,[],[1,2]>` |

The `any-negative-final-bindings` name identifies the values inspected after `any` returns.
It does not mean that `any` consumes all matcher alternatives.
With one generator, `Any.interpret` decreases its generator index on the first false result and returns `false`.
The first negative match leaves `a == []` and `b == [1,2]` in the block environment.
The value-context case exposes the same first bindings.
Evidence: [Expression.java:264](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L264)
and [Expression.java:3015](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L3015).

`All.interpret` returns `false` whenever its generator returns a false result.
It does not consider only successful solutions.
The two commands above both return `false`, including the condition that accepts the last partition.
Evidence: [Expression.java:191](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L191)
and [AndResult.java:65](../rascal/src/org/rascalmpl/interpreter/matching/AndResult.java#L65).
These are observed results for the specified conjunctions. They do not establish a general mathematical rewrite for `all`.

No additional negative conjunction probe was added.
The follow-up contains exactly the four requested commands.

## Types and evaluation order

Static incompatibility raises `UnexpectedType`. It does not simply return `false`.
Cases include tuple arity, scalar versus string, list versus scalar, set versus list, and incompatible collection element types.
The checks include positive matching, negative matching, boolean negation, conjunction, `if`, and a list generator.
`dynamic-tuple` confirms that a broad static `value` can match a suitable tuple at runtime.

`dynamic-child-labels` declares `list[tuple[int left,int right]]`, then uses `[t]` to bind its element.
`t.left` raises `UndeclaredField` for `tuple[int,int]`.
`dynamic-typed-child-labels` supplies the labels in the child pattern and succeeds, even when the subject has static type `value`.
The list matcher supplies the child's runtime value type during initialization.
Evidence: [ListPattern.java:591](../rascal/src/org/rascalmpl/interpreter/matching/ListPattern.java#L591).
The tuple matcher also uses the child's runtime value type.
Evidence: [TuplePattern.java:74](../rascal/src/org/rascalmpl/interpreter/matching/TuplePattern.java#L74).
These observations do not establish retention of parent container labels in an untyped child binding.

The matcher evaluates the RHS before it constructs the pattern.
Evidence: [MatchResult.java:46](../rascal/src/org/rascalmpl/interpreter/matching/MatchResult.java#L46).
`rhs-order-*` starts with `x = 1`. Its RHS sets `x = 2` and returns `2`.
`x := rhs()` succeeds. The next command reads `2`.
`rhs-first` also checks an immediately called function with a local declaration.

## Exercise coverage and reference constraints

The first seven cases independently check the unchanged exercise expressions for scalar, repeated-name, list, suffix, set, typed-map, and partition enumeration behavior.
Source: [LanguageExercise.rsc:276](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L276)
and [LanguageExercise.rsc:296](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L296).
The original exercise file remains unchanged.

`data`, `constructor`, and `constructor-false` check positional constructors without keyword fields.
The probe uses `MatchingTree` because the shell already exposes the final `ParseTree::Tree` type.
An initial `data Tree` command raised `UnsupportedOperation`. This naming constraint is a reference issue, not a matching failure.

Literal map patterns, regular expressions, descendant patterns, concrete syntax, and ADT keyword fields are outside these probes.
The typed-map binding case does not claim support for literal map patterns.

## Reproduction and error metadata

The run reuses Java 11, the compiled probe, the dependency classpath, and `rascal/target/classes`.
It does not compile or change reference sources.
The probe checks the evaluator class origin before it executes commands.
The first result records Java version, clean reference status, revision, run command, and SHA-256 hashes.

```sh
java -Xmx2g -cp "experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" ReferenceProbe experiments/reference/matching-cases.json experiments/reference/modules experiments/reference/matching-results.json rascal/target/classes examples
```

Run the complete input in its stored order. Do not run each command in a new session.
`freshSession: true` starts a new evaluator. Subsequent false entries inspect that same evaluator.
The cases include recovery commands after failed matching and exceptions.

The probe writes raw results. A metadata pass adds the following fields without changing raw observations:

- `freshSession` and `referenceRevision` copy the corresponding input metadata.
- `errorSpan` parses `|URI|(offset,length,<line,column>,<line,column>)` into numeric fields.
- `expectedKind`, `actualKind`, and `kindPassed` check `ArithmeticException` in the two `Throw` messages.
- `errorPoint` parses the URI, line, and column from each `Throw` message.

The probe omits `Throw.errorLocation`. Its message provides a point but no span length.
The results state this limitation through `errorSpanUnavailable`. They do not invent a length.
All 35 available raw spans parse successfully. Both exception-kind checks pass.

Changed files are the two matching JSON files and this report.
Checks: the final complete JVM run returned status zero. All 122 expectations pass.
The metadata checks confirm command order, revision, spans, kinds, and input hash.
Interface changes: none.
Unresolved issue: the tested collection cases do not expose a difference between pointwise negative matching and absence of any solution.
