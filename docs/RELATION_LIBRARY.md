# Relation library subset

Implemented: 2026-11-17.

`import Relation;` supplies these functions through the existing Rust library dispatcher:

| Function | Supported arguments and result |
| --- | --- |
| `index` | Binary relation to a map from keys to sets of values |
| `carrier` | Relation with two through five columns to its set of elements |
| `carrierR`, `carrierX` | Relation with two through five columns and a set; keep rows whose elements are all inside or all outside the set |
| `domain` | Relation with two through five columns to its first column |
| `range` | Relation with two through five columns to its remaining columns |
| `invert` | Relation with two through five columns; reverse each tuple |
| `ident` | Set to a binary identity relation |

`index` groups duplicate keys. Each mapped value is a set.
Empty relations are supported. Numeric values retain their distinction as collection keys.
Function results retain their declared collection types.
The restriction functions use the common generic element type of the relation and filter set.
Invalid arguments throw `CallFailed` with the argument list.
The functions check interruption during row processing.

Unqualified names shared with `Map`, `List`, and `ListRelation` dispatch to the applicable imported module.
Qualified calls stay in their named module.
Importing `Relation` does not make `ListRelation` functions available.
The native module uses the same ownership and typed result interfaces as the existing collection bindings.
It does not execute Java declarations or add FFI.

Other `Relation` functions remain unsupported. These include `complement`, grouping functions,
domain restrictions, range restrictions, and callback-based restrictions.
This native subset takes precedence over the bundled `Relation.rsc` source, as other native facades do.
Bundling standard-library source does not establish support for all its operations.

## Verification

The [33 reference cases](../experiments/relation-library/cases.json) cover values,
empty results, supported arities, numeric keys, column labels, qualified names,
shared library names, restriction semantics, and invalid declared argument types.
Set and map results use Rascal equality rather than display order.

```sh
python3 experiments/relation-library/run.py
cargo test --release --test relation_library
bash scripts/build-repl.sh --features browser-salix
node experiments/relation-library/wasm.cjs
```

Reference sources: `Relation.rsc` and `Prelude.indexIterable` in the pinned Rascal checkout.
Implementation: `src/session/relation_library.rs`.
The source group for SpaceTime now passes the earlier `Relation.index` Java declaration.
Its next measured failure is transitive closure in `analysis::graphs::Graph`.
