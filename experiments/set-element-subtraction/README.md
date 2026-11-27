# Single-element set subtraction

`set - element` removes a matching element and keeps the declared set type.
It uses the structural equality of set keys. An absent element leaves the set unchanged.
A right operand declared as a set still selects set difference. A right operand
declared as `value` can remove a set that occurs as an element.
See `ElementResult.subtractSet` and `SetOrRelationResult.removeElement` in the pinned JVM.

Ten pinned JVM cases match native Rust.
Seven focused native tests pass across collection expressions and relations.
The [diagnostic load](checker-load-reduced.json) passes the subtraction.
It stops at the parameterized `KeywordArguments` type in ComputeType.rsc.
The temporary load omits one rational declaration.

```sh
python3 experiments/set-element-subtraction/reference.py
cargo test --locked --release --test set_element_subtraction --test collection_expressions --test relations
```
