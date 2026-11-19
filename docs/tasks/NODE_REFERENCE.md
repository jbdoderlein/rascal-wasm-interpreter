# General node JVM reference observations

Date: 2026-11-09.
Scope: 89 cases for general nodes and the Salix Core `parseMsg("fschange", ...)` requirements.
The final verification checks 72 Boolean observations, 14 language errors, one JVM failure, and two setup commands.
A Boolean result of `false` is an observed result. It does not indicate a failed verification.

Run the checks from the repository root:

```sh
python experiments/reference/node-run.py
```

The runner reuses `experiments/reference/build/ReferenceProbe.class` and the classpath from `experiments/reference/build/classpath.txt`.
It does not compile the reference interpreter or change either reference submodule.
It compiles one supplementary diagnostic class inside `experiments/reference/node-build/` and removes that class after execution.
The supplementary class supplies runtime exception locations that the existing probe does not record.

The [environment record](../../experiments/reference/node-environment.json) contains the exact expanded Java command, Java version, classpath, revisions, and SHA-256 hashes.
Both Java entry points check the code source of `Evaluator.class` against `rascal/target/classes`.
The reference revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The Salix revision is `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
The reference worktree is clean in the recorded run.

The [case file](../../experiments/reference/node-cases.json) contains the executable commands and expected results.
The [result file](../../experiments/reference/node-results.json) contains the raw probe results.
The [diagnostic file](../../experiments/reference/node-diagnostics.json) contains full exception classes, class origins, source spans, and selected Java frames.
The runner checks diagnostic messages and locations exactly. It also checks the supplementary diagnostic records exactly.
All successful observations return structural Booleans. No check compares unordered collection display order.

The observations below describe the pinned JVM. They do not establish Rust or browser support.

Construction and fields:

- String calls construct general nodes with positional children and keyword values of different types.
- Node names preserve spaces, `::`, quotes, backslashes, and newline characters.
- A string returned by a function can supply the name during construction.
- Keyword order does not affect equality. Keyword presence and keyword values affect equality.
- Escaped keyword names work. The fschange case uses `\type`.
- A general node exposes present keywords through `.field`, `has`, and `.field?`.
- `is f` checks the node name. A missing keyword makes `has` and `.field?` return `false`.
- Functional update, such as `n[k=3]`, can add or replace a general-node keyword.
- Dotted assignment, such as `n.k="x"`, raises `UndeclaredField` for static type `node`.
- Explicit static type `value` rejects field access, indexing, `has`, and `is` with `UnsupportedOperation`.

Evidence: [NodeResult.java](../../rascal/src/org/rascalmpl/interpreter/result/NodeResult.java), methods `fieldAccess`, `fieldUpdate`, `has`, and `is`.
Assignment evidence: [Assignable.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java), `FieldAccess.assignment`.

Indexing and slicing:

- Indices address positional children. Keywords do not increase the positional arity.
- Negative indices count from the end. Definedness checks reject indices outside both bounds.
- Slice reads return lists. Forward, negative, reverse, stepped, and empty reads pass.
- Successful slice assignments preserve the node name and keywords.
- The bounded replacement `[8]` repeats across the selected positions.
- The successful bounded assignment case also checks that the previous node value remains unchanged.
- Indexed assignment on the general node raises Java `ClassCastException` at `Assignable.java:507`.

Each row below describes an independent assignment. The initial node is shown explicitly.

| Initial node | Assignment | Observed node or error |
| --- | --- | --- |
| `"f"(0,1,2,3,k=9)` | `n[1..3]=[8]` | `"f"(0,8,8,3,k=9)` |
| `"f"(0,1,2,3,4,k=9)` | `n[4..1]=[8,7]` | `"f"(0,1,8,7,8,k=9)` |
| `"f"(0,1,2,3,4,k=9)` | `n[0,2..4]=[8]` | `"f"(8,1,8,3,4,k=9)` |
| `"f"(0,1,2,3,4,k=9)` | `n[4,2..0]=[8]` | `"f"(0,1,8,3,8,k=9)` |
| `"f"(0,1,2,k=9)` | `n[1..1]=[8]` | `"f"(0,1,8,2,k=9)` |
| `"f"(0,1,2,k=9)` | `n[1,1..2]=[8]` | `"f"(0,8,2,k=9)` |
| `"f"(0,1,2,k=9)` | `n[0..2]=[]` | `IndexOutOfBounds(0)` |

Equal bounds insert after the selected child in the tested case.
A zero step replaces one child in the tested case.
An empty replacement does not delete the selected children in the tested case.
These boundary results must not be replaced with assumed list semantics.
Evidence: `Slice.assignment` and `SliceStep.assignment` in [Assignable.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java).

Matching and ADTs:

The setup declares `data NodeRef = nr(int child, int kw=7) | leaf(int child);`.

| Command or condition | Observed result |
| --- | --- |
| `"nr"(1)==nr(1)` | `false` |
| `"nr"(1,kw=7)==nr(1,kw=7)` | `false` |
| `"nr"(int x) := nr(1)` | `true` |
| `leaf(int n) := "leaf"(3)` | `true` |
| `NodeRef n := "nr"(1)` | `false` |
| `node n := "f"()` | `true` |
| `foo(int n) := "foo"(3)` with no declaration for `foo` | `true` |
| The same pattern inside a scope with `str foo="bar"` | `true` |
| `"f"(int x,_) := "f"(1,true,k=2)` | `true` |
| `"f"(int x,k=str s) := "f"(1,k="yes",extra=3)` | `true` |
| `"f"(k=int x) := "f"(k="yes")` | `false` |
| `"f"(missing=_) := "f"()` | `false` |
| `"f"(_) := "f"(1,2)` | `false` |
| `"f"(*xs) := "f"(1,2)` | `false` |
| `"nr"(int n,kw=7) := subject`, where `node subject=nr(1)` | `true` |
| `"nr"(int n,kw=7) := "nr"(1)` | `false` |
| `"nr"(1,unknown=_) := nr(1)` | `UndeclaredField` |
| `nr(1,unknown=_) := nr(1)` | `UndeclaredField` |

A declared constructor pattern can match a general node. Do not require matching ADT identity for that pattern case.
A typed ADT variable still rejects the general node.
A bound string identifier does not change the fixed name in the tested identifier pattern.
Evidence: [Expression.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java), `CallOrTree.computeConstructorType`, returns `null` when no function exists.
Evidence: [NodePattern.java](../../rascal/src/org/rascalmpl/interpreter/matching/NodePattern.java), `initMatch`, checks names, positional arity, and comparable types.

A quoted pattern uses the actual ADT declaration to evaluate an omitted keyword default.
A general node supplies no such default, even when its name equals the constructor name.
An unknown keyword on an ADT subject requests default evaluation and raises `UndeclaredField` in these two patterns.
The JVM reports the `nr` declaration as the source location for both errors.
Evidence: `NodePattern.initMatch`, lines 171–188, and `ConstructorFunction.computeDefaultKeywordParameter`.

The variable-prefix pattern `n:"f"(int x)` binds the complete subject, including its keywords.
The reference also accepts `str name(int x) := "f"(1)` as a dynamic name pattern.
The coordinating implementation supports typed name patterns. Interpolated name patterns remain outside the supported subset.
This observation does not expand that scope.
The tested rest pattern fails against two children. This report makes no broader claim about rest patterns.

The fschange observation constructs nested `"object"` nodes and matches:

```rascal
"object"(root=node r, \type=str t, changedHandle=node c)
```

The match succeeds with an extra subject keyword.
The bound values support `r.kind`, `c.name`, and the string event type.
This case follows [Core.rsc](../../salix-core/src/main/rascal/salix/Core.rsc), lines 397–409.
The probe does not import or execute the complete Core module.

Static type remains relevant for ADT fields.
For `node n=nr(1)`, the positional field `n.child` works, but `n has kw` and `n.kw?` return `false`.
The expression `n.kw` raises `NoSuchField("kw")`.
For `NodeRef n=nr(1)`, `n.kw` returns `7`.
Construction accepts `nr(1,unknown=2)` and stores the explicit keyword.
A functional update `nr(1)[unknown=2]` raises `NoSuchField("unknown")`.
No selected case raises an exception named `UndefinedKeyword`.
Use the recorded classes and exception values instead of that assumed name.

Traversal:

- Default, bottom-up, top-down, bottom-up-break, top-down-break, innermost, and outermost all visit positional and keyword values.
- Each strategy changes `"f"(1,k=2)` to `"f"(11,k=12)` with the tested integer rewrite.
- The repeated strategies use a terminating guard, `case int x => x+10 when x<10`.
- The default observation records positional value `1` before keyword value `2`.
- A string rule visits the keyword string in `"f"(k="v")`. It does not visit the node name.

Evidence: [TraversalEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TraversalEvaluator.java), `traverseNodeOnce`.
These flat cases establish keyword traversal for all strategies.
They do not establish nested parent replacement order or an order among multiple keywords.

Selected Node operations:

- `getName`, `arity`, `getChildren`, and `getKeywordParameters` inspect general nodes.
- `makeNode` accepts a child list and an explicit `keywordParameters` map.
- `setKeywordParameters` replaces the keyword map. It does not merge the old map.
- `unset` removes one keyword or all keywords. Removing an absent keyword succeeds.
- `unsetRec` removes keywords from the retained positional tree.

Evidence: [Node.rsc](../../rascal/src/org/rascalmpl/library/Node.rsc) and the corresponding executable cases.
Deprecated annotation aliases, random nodes, and display functions remain outside this bounded set.

Error evidence follows. The diagnostic file preserves full messages and Java frames.
A missing Rascal source span for the Java failure is explicit. No location was inferred for that failure.

| Case | Exception | Exact source span |
| --- | --- | --- |
| `node-pattern-adt-unknown-quoted` | `UndeclaredField` | `\|test:///repl/node-adt\|(36,1,<1,36>,<1,37>)` |
| `node-assignment` | `UndeclaredField` | `\|test:///repl/node-assignment\|(37,3,<1,37>,<1,40>)` |
| `node-value-read` | `UnsupportedOperation` | `\|test:///repl/node-value-read\|(32,1,<1,32>,<1,33>)` |
| `node-value-has-is` | `UnsupportedOperation` | `\|test:///repl/node-value-has-is\|(32,1,<1,32>,<1,33>)` |
| `node-value-index` | `UnsupportedOperation` | `\|test:///repl/node-value-index\|(32,1,<1,32>,<1,33>)` |
| `node-index-update` | `ClassCastException` | `Not supplied by the JVM exception` |
| `node-index-out` | `IndexOutOfBounds(0)` | `\|test:///repl/node-index-out\|(6,1,<1,6>,<1,7>)` |
| `node-index-negative-out` | `IndexOutOfBounds(-2)` | `\|test:///repl/node-index-negative-out\|(8,1,<1,8>,<1,9>)` |
| `node-index-type` | `UnexpectedType` | `\|test:///repl/node-index-type\|(7,3,<1,7>,<1,10>)` |
| `node-missing-field` | `NoSuchField("missing")` | `\|test:///repl/node-missing-field\|(0,5,<1,0>,<1,5>)` |
| `node-value-is` | `UnsupportedOperation` | `\|test:///repl/node-value-is\|(29,1,<1,29>,<1,30>)` |
| `node-pattern-adt-unknown-typed` | `UndeclaredField` | `\|test:///repl/node-adt\|(36,1,<1,36>,<1,37>)` |
| `node-adt-node-missing-default` | `NoSuchField("kw")` | `\|test:///repl/node-adt-node-missing-default\|(29,1,<1,29>,<1,30>)` |
| `node-slice-update-empty-replacement` | `IndexOutOfBounds(0)` | `\|test:///repl/node-slice-update-empty-replacement\|(35,1,<1,35>,<1,36>)` |
| `node-adt-undefined-keyword` | `NoSuchField("unknown")` | `\|test:///repl/node-adt-undefined-keyword\|(14,1,<1,14>,<1,15>)` |

The user requires local `UnsupportedOperation` diagnostics for internal Java failures.
That requirement applies to the observed indexed-assignment failure.
This report records the JVM failure separately from language errors.
It does not claim that the local runtime implements that diagnostic.

Changed files:

- `experiments/reference/node-cases.json`
- `experiments/reference/node-results.json`
- `experiments/reference/node-diagnostics.java`
- `experiments/reference/node-diagnostics.json`
- `experiments/reference/node-run.py`
- `experiments/reference/node-environment.json`
- `docs/tasks/NODE_REFERENCE.md`

Executed check: `python experiments/reference/node-run.py`.
The final run checks 89 expected outcomes and 15 exact diagnostic records.
No runtime, parser, test-suite, reference-source, or shared-interface file changed in this task.
The main agent retains the agreed `Value::Node { name, children, keywords }` interface.
The coordinating agent must review the observations before integration.

Unresolved scope: complete Core execution, broader rest patterns, nested strategy differences, and all other Node library operations.
No Rust, Wasm, or browser checks ran for this reference-only task.

Coordinator extension: nine further Boolean observations check list element append and prepend, declared-value operands, typed node-name binding, single untyped splice arguments, and name rejection before keyword default evaluation. The complete rerun matched all 89 outcomes and all 15 diagnostic records.
