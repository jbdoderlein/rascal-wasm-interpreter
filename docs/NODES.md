# General nodes

Implemented: 2026-11-09.
Salix Core uses general nodes in its filesystem event decoder.
This increment adds those values to the existing parser, evaluator, scope store, and collector.
It does not add a JSON library or a browser event host.

## Construction and fields

A string call constructs a general node.
The string can be a literal, a variable, or the result of an expression.
Positional arguments become children. Keyword arguments become explicit keyword values.

```rascal
node event="object"("child"(1),kind="added");
event[0];                   // "child"(1)
event.kind;                 // "added"
event has kind;             // true
event is object;            // true
node changed=event[kind="removed"];
event.kind;                 // "added"
changed.kind;               // "removed"
```

Nodes are immutable. An update produces another value.
A keyword read has static type `value`.
An ADT viewed as `node` retains typed positional field reads, but it exposes only explicit keyword values.
Functional updates through this view add or replace keywords. They do not change positional fields with the same name.
A general node and an ADT constructor remain unequal, even when their names and children match.
A general node can be a collection element or key.
The collector traces closures in both children and keywords.

The existing Node operations support general nodes and ADTs, including generic ADTs.
`getChildren` returns `list[value]`.
`getKeywordParameters` returns explicit keywords and does not evaluate defaults.

## Patterns and visits

Quoted name patterns match general nodes and ADT values by name and positional arity.
They permit typed child and keyword patterns.
A missing requested keyword on a general node makes the match fail.
An ADT subject can supply its declared keyword default.
An unknown ADT keyword produces the pinned error, including its declaration source position in the checked cases.
Unrequested keywords do not prevent a match.

```rascal
"object"(node child,kind=str action) := event;
str name(node child) := event;
```

The first match binds the child and action.
The second match binds the node name and child.
An undeclared identifier prefix, such as `object(node child)`, also matches that fixed node name.
A declared constructor pattern can match a general node with the same name.
A typed ADT binding still rejects the general node.
An untyped splice argument in a node pattern matches one child. It does not flatten the argument list.
Typed splice arguments remain explicitly unsupported in this context.

Salix uses this form to inspect event records:

```rascal
"object"(root=node r,\type=str t,changedHandle=node c) := record;
```

All existing visit strategies traverse positional children and explicit keyword values.
They do not visit the node name as a string child.
Reconstruction retains the name and unchanged keywords.
The shared visit depth limit and interruption behavior remain in effect.

```rascal
visit("pair"(1,k=2)) { case int n => n+1 }
// "pair"(2,k=3)
```

List operations also permit element append and prepend, such as `[1]+2` and `0+[1]`.
They retain the applicable declared element types.
A list held in a declared `value` operand remains one nested element in these operations.

## Indexes, slices, and errors

Indexes address positional children. Negative indexes count from the end.
Index reads have static type `value`.
Slices of nodes and ADTs return `list[value]`.
General-node slice assignments preserve the name and keywords.
The pinned node replacement algorithm differs from list replacement at equal bounds and zero steps.

| Initial node | Assignment | Result |
| --- | --- | --- |
| `"f"(0,1,2,3)` | `n[1..3]=[8]` | `"f"(0,8,8,3)` |
| `"f"(0,1,2)` | `n[1..1]=[8]` | `"f"(0,1,8,2)` |
| `"f"(0,1,2)` | `n[1,1..2]=[8]` | `"f"(0,8,2)` |
| `"f"(0,1,2)` | `n[0..2]=[]` | `IndexOutOfBounds` |

Dotted assignment through declared `node` produces `UndeclaredField`, as the pinned interpreter does.
Use `n=n[field=replacement]` for keyword changes.
The pinned interpreter fails internally on general-node indexed assignment. This runtime reports `UnsupportedOperation` for that case.
Slice bounds outside the supported signed 32-bit reference range also report `UnsupportedOperation`.
Node ordering and additional Node library exports remain unsupported.
The checked visit cases do not establish the iteration order between multiple keyword fields.

## Reference checks

[The JVM report](tasks/NODE_REFERENCE.md) records 89 observations and 15 diagnostic records.
The shared native and Wasm fixture selects 92 checks.
It includes 82 node observations and ten earlier node traversal observations.
Fourteen expected language errors include exact source positions.
One additional check records the indexed-assignment JVM failure separately.
Seven observations require additional Node library exports and remain excluded.

Regenerate the fixture with `python3 experiments/nodes/prepare-checks.py`.
Run the JVM observations with `python3 experiments/reference/node-run.py`.
The reference submodules remain unchanged.

Executed checks:

- 381 native tests passed with all features.
- The shared node fixture passed 92 native and Wasm checks.
- BetterRascal Wasm passed 578 checks. The terminal Wasm passed 1,297 checks.
- Chromium passed 114 checks with no page errors.
- LanguageExercise passed 55 cases. It recorded 27 unsupported cases. All 82 native and Wasm outcomes match.
- Formatting and Clippy with all features passed.
- The pinned JVM runner matched 89 node observations and 15 diagnostic records.

The final default Wasm artifact has 2,068,853 bytes.
Both browser interfaces contain that artifact. The `browser-content` feature remains disabled in the build.
