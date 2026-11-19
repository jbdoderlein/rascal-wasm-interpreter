# Relation closure

Implemented: 2026-11-17.

The runtime supports transitive closure (`r+`) and reflexive transitive closure (`r*`)
for binary set relations and binary list relations.
The operators require no library import.
They use the shared parser and the existing typed evaluator.
No module, memory ownership, or browser interface changes are added.

## Values and types

Set closure includes every pair connected by a path.
Reflexive closure also includes an identity pair for each endpoint present in the input.
Cycles can produce identity pairs in transitive closure alone.
Set results remove duplicate pairs. Numeric collection keys retain their distinction.

List closure retains the original rows and their duplicates.
It appends each new pair once, in the reference's composition-round order.
List reflexive closure appends identity pairs in reverse carrier order.
Those appended pairs can duplicate existing identity pairs.

The result retains the operand's declared type and field labels.
If new pairs do not fit that type, the operation reports `UnexpectedType`, as the reference does.
For example, `{<1,"a">}+` succeeds, but `{<1,"a">}*` fails:
its identity pairs need a wider type than `rel[int,str]`.
Declaring the relation as `rel[value,value]` permits those pairs.

Empty relations and list relations are supported.
Nonempty relations with other arities report `Arity`.
Unsupported operand types, including a declared `value`, report `UnsupportedOperation`.

## Parsing

Closure binds at the selector precedence level defined by `Rascal.rsc`.
Use parentheses to select or call a closure result, for example `(r+)[start]`.
The parser preserves the reference exclusions for calls, subscripts, slices,
projections, subtraction, and assignment operators.

`1+` is a complete closure expression with an unsupported operand type.
It is no longer treated as incomplete addition.
`1/` remains incomplete input.
The pinned JVM reports `1+2*-3` as ambiguous. Write `1+2*(-3)` for multiplication by a negative number.
The native parser reports this with diagnostic kind `Ambiguity`; the JVM exception is `Ambiguous`.

## Execution limits

Set closure uses an adjacency list and a traversal from each source node.
List closure uses composition rounds to retain the reference order.
Endpoint indexing uses the existing Rascal collection equality.
Temporary node indices belong to one operation and are discarded afterward.

Both paths check interruption during indexing and traversal.
The input and session bindings remain valid after interruption.
Input and output are limited to 100000 rows for these operations.
Exceeding the limit reports `ResourceLimit` and does not return a partial closure.

## Verification

The [comparison cases](../experiments/relation-closure/cases.json) contain 37 JVM observations.
They cover paths, cycles, empty inputs, numeric keys, mixed types, labels,
list order and duplicates, operator precedence, assignment boundaries, ambiguity, and expected errors.
Set results use Rascal equality rather than display order.
Native and production Wasm match these observations, with the documented ambiguity class mapping.
Native and Wasm checks also cover interruption, unchanged inputs, retained bindings, and the row limit.

The language-exercise adapter now permits one million checkpoints per operation.
The previous 250000 limit stopped a supported loop declaration after the grammar grew.
The fixture, original test bodies, and supported-case expectations remain unchanged.

```sh
python3 experiments/relation-closure/run.py
cargo test --release --test relation_closure
bash scripts/build-repl.sh --features browser-salix
node experiments/relation-closure/wasm.cjs
```

Reference sources: `Rascal.rsc`'s closure productions, `RelationResult.transitiveClosure`,
`RelationResult.transitiveReflexiveClosure`, and the corresponding `ListRelationResult` methods.
The pinned JVM checks establish the list order and type failures.

The SpaceTime source group now passes its closure expressions.
Its next measured failure is the Java-backed `Graph.shortestPathPair` declaration.
