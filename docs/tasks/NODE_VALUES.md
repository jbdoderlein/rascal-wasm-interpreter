# Bounded general-node values

Date: 2026-11-09.
Status: implemented within the assigned value-layer scope.
The main task owns parser, session dispatch, matching, and traversal changes.

## Shared interface

`Value::Node { name: String, children: Vec<Value>, keywords: BTreeMap<String, Value> }` is the agreed representation.
The runtime type is the existing `Type::Node`.
No public Rust interface or library export is added.

## Reference evidence

The pinned Rascal revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
Its `pom.xml` selects vallang `1.1.1`.
The implementation follows these sources:

- `rascal/src/org/rascalmpl/interpreter/result/NodeResult.java`: fields, explicit keywords, `has`, definedness, subscripts, and read slices.
- `rascal/src/org/rascalmpl/interpreter/result/ElementResult.java`, `equalityBoolean`: equality delegates to vallang value equality.
- vallang `1.1.1`, `impl.persistent.Node.equals`: nodes require the same implementation class, name, and children.
- vallang `1.1.1`, `impl.fields.NodeWithKeywordParametersFacade.equals`: equality also compares explicit keywords.
- `rascal/src/org/rascalmpl/library/Prelude.java`: `arity`, `getName`, `getChildren`, `getKeywordParameters`, and `toString`.
- `rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java`: `FieldAccess`, `Subscript`, `Slice`, and `SliceStep`.
- vallang `1.1.1`, `INode.replace`: the separate node slice replacement algorithm.

The vallang evidence came from `javap -c` on the pinned `1.1.1` jar in the local Maven repository.
Older available source jars were not used as the final authority.
The separate reference task owns JVM comparison probes.
This report does not claim execution of those probes.

## Implemented behavior

Nodes display a quoted name, positional children, and explicit keywords.
Equality compares the name, children, and explicit keyword map.
A general node and an ADT constructor remain unequal in both directions, including collection key equality.
Existing ADT equality remains unchanged.

Node fields expose explicit keyword values with static type `value`.
Missing fields produce `NoSuchField`.
`has` and definedness return false for absent keywords.
A functional node update adds or replaces any keyword without changing the original value.
An ADT viewed as `node` retains positional field access and its positional field type.
A functional update through this view changes a keyword, even if a positional field has the same name.
The positional field retains read precedence.

The scope collector traces both node children and keyword values.
Closures inside either position retain their captured scopes.
Removing the node releases scopes that have no other reachable owner.

The existing five Node library operations accept general nodes and ADTs, including generic ADTs.
`getChildren` returns `list[value]`.
`getKeywordParameters` returns the explicit keyword map with type `map[str,value]`.
It does not evaluate ADT keyword defaults.

Read slices accept general nodes and ADTs and return their positional children as a list.
Node slice replacement accepts a list and retains the node name and keywords.
Replacement uses a separate translation of `INode.replace`.
It does not use the list replacement helper.

The reference replacement algorithm uses a reverse branch when the first and end positions are equal.
For a nonempty replacement, this branch inserts reversed replacement children after that position.
A zero step still advances one child after each replacement.
Thus, a zero step can succeed and does not imply an unsupported operation.
An empty replacement succeeds when the algorithm does not request a replacement child.
If the algorithm requests a child from an empty replacement, Rust reports `IndexOutOfBounds`. The coordinator checked the pinned runtime exception and corrected this case.

## Session hooks and boundaries

The main task must construct `Value::Node` for the supported string calls.
It must support the new variant in `is`, numeric reads, and key definedness.
Numeric reads through `node` have result type `value`.
Node and ADT read slices have result type `list[value]`.

For functional `[field=replacement]` updates on declared `node`, bypass the preliminary field read and replacement subtype check.
Call `fields::replace` directly and preserve the receiver type.
Keep dotted node assignment as `UndeclaredField`.
`Assignable.FieldAccess` has no general-node assignment branch.
Keep general-node indexed assignment as explicit `UnsupportedOperation`.
The pinned `Assignable.Subscript` casts that value to `IConstructor` and fails in the JVM.

Enable node slice assignment in session dispatch through `collections::replace_slice`.
This helper adds replacement support only for general nodes.
ADT slice replacement behavior remains unchanged.
The helper rejects bounds outside signed 32-bit integers and arithmetic overflow cases with `UnsupportedOperation`.
It does not imitate Java integer overflow or narrowing.
General-node ordering and additional Node library functions remain outside this bounded task.
Traversal remains owned by the main task.

## Changed files

- `src/value.rs`: node representation, type, display, equality, and unit checks.
- `src/fields.rs`: node field operations and required ADT projections through `node`.
- `src/scopes.rs`: node tracing and scope lifetime checks.
- `src/collections.rs`: node and ADT read slices, separate node replacement, and unit checks.
- `src/session/string_library.rs`: extend the existing five Node operations.
- `tests/node_values.rs`: retained mutable closures, immutable updates, errors and source bounds, library calls, and slices.
- `docs/tasks/NODE_VALUES.md`: task report and integration contract.

## Executed checks

- `cargo test --lib node`: 6 passed.
- `cargo test --test node_values`: 4 passed with the main task's current session hooks.

- `cargo test --lib --test node_values --test fields --test text_library --test definedness_updates --test stdlib_extras`: 181 passed.
- `rustfmt --edition 2021` completed for all changed Rust files.

No parser, session dispatch, function, matching, or traversal file was changed by this task.
The final reference comparison remains the responsibility of the coordinating task.

Coordinator correction: the final comparison identifies an empty replacement failure as the catchable Rascal `IndexOutOfBounds`, rather than an internal JVM failure. The runtime and the integration expectation now use that diagnostic.
