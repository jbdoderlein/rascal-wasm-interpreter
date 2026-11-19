# Pinned traversal and accumulation reference

The pinned JVM matches 182 probe expectations and one separate fatal-error check.
These checks establish reference behavior. They do not establish Rust, Wasm, browser, or unchanged Salix support.

| Fixture | Checks | Result |
| --- | ---: | --- |
| Main | 168 | All expectations match. A repeated run gives identical observations. |
| Edge cases | 14 | All expectations match. A repeated run gives identical observations. |
| Fatal error | 1 | The process exits with the expected `ImplementationError` diagnostic. |

| Observation category | Count |
| --- | ---: |
| Successful behavior | 118 |
| Additional reference observations | 22 |
| Expected language errors | 20 |
| Upstream Java errors or escaped control exceptions | 15 |
| Fatal upstream error | 1 |
| Setup | 7 |

An expectation match does not mean successful language execution.
The categories keep language results, language errors, and upstream errors separate.
The main suite directly calls 12 upstream accumulation tests and five upstream visit tests.
All 17 return `true`.

## Files and execution

Each fixture has cases, results, and environment files:

- [Main cases](../../experiments/reference/traversal-accumulation-cases.json), [results](../../experiments/reference/traversal-accumulation-results.json), and [environment](../../experiments/reference/traversal-accumulation-environment.json).
- [Edge cases](../../experiments/reference/traversal-accumulation-edge-cases.json), [results](../../experiments/reference/traversal-accumulation-edge-results.json), and [environment](../../experiments/reference/traversal-accumulation-edge-environment.json).
- [Fatal case](../../experiments/reference/traversal-accumulation-fatal-cases.json), [result](../../experiments/reference/traversal-accumulation-fatal-results.json), and [environment](../../experiments/reference/traversal-accumulation-fatal-environment.json).

New modules contain the bounded examples:

- [Fixtures.rsc](../../experiments/reference/modules/traversal/Fixtures.rsc) defines ADTs, lazy defaults, append functions, and simplified Salix functions.
- [Edges.rsc](../../experiments/reference/modules/traversal/Edges.rsc) defines the generic ADT for replacement checks.

The Rascal revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The Salix revision is `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
Both reference worktrees were clean.
The existing `ReferenceProbe` loads the evaluator from `rascal/target/classes` and checks its origin.
Its source, compiled class, classpath file, and evaluator hash match the existing module reference environment.
No Java compilation or Maven build was necessary.

The environment files record the exact commands, Java version, revisions, hashes, exit codes, and probe output.
Run the two nonfatal suites from the repository root:

```sh
python3 - <<'PY'
import json
import subprocess
for suffix in ['', '-edge']:
    path = 'experiments/reference/traversal-accumulation' + suffix + '-environment.json'
    with open(path) as source:
        command = json.load(source)['run_command']
    subprocess.run(command, check=True)
PY
```

The fatal command intentionally exits with code 1.
`ReferenceProbe` cannot catch this Java `Error` and cannot write its result file.
The saved fatal result comes from a separate process check of the exit code and stderr.
Do not interpret an existing result file as evidence that a new fatal run completed.

The probe checks exception class names.
A separate Python check also compared 35 complete diagnostic messages and their exact locations.
The case files retain these assertions as `expectedDiagnostic` metadata.
`ReferenceProbe` ignores this supplementary metadata.
Static errors retain source spans and span text. Java exceptions without locations retain a null location.
Unordered values use Boolean comparisons or set conversions. Lists check execution order.

## Map generators

Map generators enumerate keys, not values or entry tuples.
Typed patterns filter mixed key types. A statically incompatible pattern raises `UnexpectedType`.
List, set, and map comprehensions, quantifiers, product generators, tuple patterns, and `for` use the tested keys.
The source expression runs once per active generator.
Reassignment of the source variable does not change the active iterator.

The tested `all(int k <- (), k > 0)` returns `false`.
The corresponding empty `any` also returns `false`.
This observation must not be replaced with an assumed universal-quantifier identity.

Evidence: cases `ta-map-*`, [IteratorFactory.java](../../rascal/src/org/rascalmpl/values/iterators/IteratorFactory.java),
[EnumeratorResult.java](../../rascal/src/org/rascalmpl/interpreter/matching/EnumeratorResult.java),
and [Expression.All](../../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java:152).

## Accumulating statements

`for`, `while`, and `do` return the appended values in order.
A loop without append returns `[]`. Its dynamic type is `list[void]`.
A nonempty integer result has dynamic type `list[int]`.
Appending a list adds one list element. It does not splice the list.
The tested `append *[1,2]` raises Java `UnsupportedOperationException`.

Blocks do not create accumulators. This includes empty, nested, and labeled blocks.
A nonempty block returns its final statement result.
An append in a nested block uses the enclosing loop accumulator.
A block label cannot receive append values.
An explicit loop label selects the closest matching accumulator.
An unlabeled append selects the closest captured accumulator.
An inner loop consumes its own appends unless an explicit target selects the outer loop.
Appending an inner loop result adds a nested list.

Completed appends remain after `break`, `continue`, or loop failure.
An unlabeled `fail` inside an `if` can be consumed by that `if` before execution continues.
Thus, `ta-append-fail-before` returns both loop values.
A direct loop failure after append preserves the append.
A function return inside the loop exits the function with its explicit return value.
Generator bindings do not escape their scopes.
Unknown and expired append labels raise `UnguardedAppend`.

Closures capture a cloned stack of shared accumulator objects:

| Case | Pinned observation |
| --- | --- |
| Function defined outside a loop, called inside that loop | `UnguardedAppend` |
| Closure defined and called inside a loop | Append reaches the captured accumulator. |
| Captured closure called inside another loop | It still selects its captured accumulator. |
| Captured closure called after a nonempty accumulator completes | Java `UnsupportedOperationException`: `Mutation of a finalized list is not supported.` |
| Captured closure called after an accumulator completes without a writer | Append succeeds. The loop result stays `[]`. Repeated calls also succeed. |

Evidence: `ta-append-*`, `ta-closure-*`, [Accumulator.java](../../rascal/src/org/rascalmpl/interpreter/Accumulator.java:46),
[RascalFunction capture](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java:109),
[call context](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java:293),
and [upstream accumulation tests](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Accumulating.rsc).

## Accumulators in string templates

All three exact commands parse and return the requested values on the pinned JVM:

| Case | Actual result |
| --- | --- |
| `ta-template-if-hidden-accumulator` | `["x"]` |
| `ta-template-for-hidden-accumulator` | `["x"]` |
| `ta-template-if-explicit-outer` | `[9,"x"]` |

The first template contains `<if(true){ append 9;>x<}>`.
Its unlabeled append does not reach the outer loop accumulator.
The second template contains `<for(j<-[2]) { append 9;>x<}>`.
Its template loop also prevents the unlabeled append from reaching the outer loop.
The third case labels the outer loop `out` and uses `append out: 9` inside the template if.
That explicit target reaches the outer accumulator before the completed string is appended.

`StringTemplateConverter` surrounds an interpolated string with a hidden labeled loop that executes once.
It converts a template for into another accumulating loop.
`Accumulator.done()` returns the collected template string when its string field exists.
The numeric append therefore does not become part of the returned template value in these cases.
These observations distinguish the hidden accumulator from the explicit outer accumulator.

Evidence: the three `ta-template-*` cases,
[StringTemplateConverter.java](../../rascal/src/org/rascalmpl/interpreter/StringTemplateConverter.java:62),
[template for conversion](../../rascal/src/org/rascalmpl/interpreter/StringTemplateConverter.java:370),
and [Accumulator.done](../../rascal/src/org/rascalmpl/interpreter/Accumulator.java:61).

## Control labels

Explicit matching labels work for the tested `for` break, continue, and fail cases.
A labeled `for` consumes an unlabeled direct `fail`.
An unlabeled `break` or `continue` in a labeled `for` raises Java `NullPointerException`.
The nested tests also raise this error. They do not skip the labeled loop.
A labeled `while` with an unlabeled break also raises Java `NullPointerException`.

Unknown labels escape `for` or `while` as Java `BreakException` or `ContinueException`.
The tested `do` consumes break and continue with unknown labels.
Keep these upstream outcomes separate from successful language behavior.

Evidence: `ta-for-*`, `ta-while-*`, `ta-do-*`, and [Statement.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java).

## Visit behavior

Default visit uses bottom-up order.
The fixtures cover bottom-up, top-down, both break strategies, innermost, and outermost.
The list reduction example returns `[306]` bottom-up and `[106]` top-down.
It returns `[101,102,103]` with bottom-up-break and `[6]` with top-down-break.
Innermost and outermost reduce the guarded integer example to `[0]`.
Their action traces distinguish child-first `[2,1]` from parent-first `[1,2]` execution.

A successful action can stop a break strategy without replacement.
An arrow rewrite can use guard conditions and pattern backtracking.
Statement actions can change outer bindings. `insert` ends the action immediately.
The first successful case prevents later cases from executing for that subject.
A failing action retries pattern alternatives, then later cases.
Action side effects survive failure.
The tests include list splits, set patterns, constructor patterns, default actions, and retained action closures.
A pattern binding does not escape its case scope.
A return from a visit action exits the surrounding function.

Visit consumes named `fail`, including an unknown label and the current visit label.
The following cases all succeed: `ta-edge-named-fail-unknown`, `ta-edge-named-fail-current`, and `ta-edge-named-fail-default`.
`insert absent:` ignores its data target and inserts in the current visit.
Insert outside visit raises `UnguardedInsert`.
A default action with insert raises Java `NullPointerException` in the pinned interpreter.

Traversal visits positional children before the tested explicit keyword value.
It visits list elements, tuple fields, map keys and values, sets, nodes, ADTs, and reified type structure.
A one-entry map visits its key before its value.
Explicit keyword values are traversed. The tested missing keyword default stays lazy during traversal.
The default counter tuple is `<0,0,2,7,1>` for construction, traversal, positional read, default read, and final counter.
A source location stays atomic in the tested integer rewrite.
Original collection and ADT values remain unchanged.

Map key collisions retain one entry. Set rewrites remove duplicate elements.
The unequal map-value collision check accepts either winning value.
It does not impose a map iteration order or a collision winner across implementations.

Evidence: `ta-visit-*`, `ta-edge-named-fail-*`,
[Visit.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Visit.java),
[TraversalEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TraversalEvaluator.java),
[Cases.java](../../rascal/src/org/rascalmpl/interpreter/utils/Cases.java),
and [upstream visit tests](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Visit1.rsc).

## Replacement types and upstream limits

An integer pattern with a string replacement raises `UnexpectedType`, including statement insert.
The diagnostic location covers the visit expression in the tested cases.
A subject declared as `value` does not remove the integer pattern constraint.
A broad `value` pattern can permit a string replacement.
Explicit top-down visit returns that string for an integer root.
Default visit with the same integer root raises fatal `ImplementationError` during its final type check.
A root declared as `value` permits the tested default replacement.

Default visit preserves the subject's static type.
Explicit bottom-up visit returns the reconstructed dynamic type.
The field-access pair therefore rejects `y.n` after default visit of a `value` binding, but returns `1` after explicit bottom-up visit.

Top-down dispatch uses the original value kind after replacement.
List-to-node, node-to-list, and set-to-map replacements raise Java `ClassCastException`.
Top-down-break permits the tested list-to-node replacement because it stops before child traversal.

Generic reconstruction can infer new positional type arguments.
The tested `edgeBox(1)` becomes `edgeBox("s")` with the matching new dynamic type.
An explicit keyword can become a string while the positional argument remains integer.
The resulting value is `edgeBox(1,extra="s")`. Its dynamic type still matches `edgeBox(1)`.
The pinned reference therefore does not enforce the original keyword type in this case.

Rewriting `#list[int]` changes its symbol to the symbol of `#list[str]`.
Its runtime type parameter remains `list[int]`. The complete result is unequal to both original type literals.
The detail tuple is `<true,false,true,false>` for the saved symbol, value, and runtime-type comparisons.
This is a reference observation. It does not authorize silently changing runtime type invariants.

Evidence: `ta-visit-replacement-*`, `ta-visit-result-*`, `ta-visit-reified-*`, `ta-edge-top-*`, and `ta-edge-generic-*`.
The [default type check](../../rascal/src/org/rascalmpl/semantics/dynamic/Visit.java:65) explains the fatal error.
The [original-kind dispatch](../../rascal/src/org/rascalmpl/interpreter/TraversalEvaluator.java:126) explains the cast errors.
The [case type check](../../rascal/src/org/rascalmpl/interpreter/TraversalEvaluator.java:688) checks replacement types.

## Salix shapes, interfaces, and remaining limits

The simplified `bareHtml` function traverses nested keyword children and removes event and property maps.
It retains tag names, children, and attributes. The original value keeps its events.
The simplified `diffMap` function checks changed, removed, unchanged, and new keys.
A set comparison checks unordered edits. A single-key case checks removal-before-addition order.
These functions use supported value types and omit Salix imports, callbacks, and host operations.

Evidence: `ta-salix-*`, [Salix bareHtml](../../salix-core/src/main/rascal/salix/Node.rsc:47),
and [Salix diffMap](../../salix-core/src/main/rascal/salix/Diff.rsc:218).

No production interface changed. No runtime or reference source changed.
Only the fixture files, two new modules, and this report changed in this task.
The coordinator received early closure, label, replacement, and named-fail findings through task messages.
The coordinator must review these observations before integration.

These small cases do not establish complete visit support.
String regular-expression traversal, concrete syntax trees, relations, and nonterminating fixed points remain outside this slice.
The collision fixture leaves the unequal-value winner unspecified.
Java errors without a source location do not establish a language diagnostic span.
No unsupported upstream error is counted as successful language execution.
