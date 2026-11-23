# Relation selection with multiple indices

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Supported behavior

The expression parser now retains all indices in a subscript expression.
Relation selection uses each index to match one leading field. It projects the remaining fields.
A scalar index matches by structural equality. A set index selects any matching member.
A wildcard `_` matches every value in that field.

```rascal
rel[int,str,int] rows = {<1,"x",10>, <1,"y",20>};
rows[1,"x"] == {10};
rows[1,_] == {10,20};
rows[{1},{"x","y"}] == {10,20};
```

Selection must leave at least one field. One remaining field produces a collection of values.
More than one remaining field produces a relation. Result types omit field labels.
List relations preserve row order and duplicates. Set results remove duplicate values.
A single integer still indexes a list relation by position. A set containing an integer selects rows by that key.
Set-valued fields distinguish a scalar set key from a set of candidate set keys by static type.
Key types must be comparable to their corresponding field types.
The selected cases include a num field with an int key and rejection of a real key for an int field.

The receiver executes first. Non-wildcard indices then execute once, from left to right.
Interruption during selection preserves completed key effects. A later command can use the same session.
Definedness evaluates indices but checks relation arity only. It does not validate their types or search for matching rows.
An empty list relation has runtime arity zero for definedness, as in the reference.
Multiple indices on ordinary maps and lists produce UnsupportedSubscriptArity.

This implementation extends the existing relation selector, projection, value, and type paths.
It does not change the parser engine, module interface, host imports, or scope ownership.
Assignment targets remain unchanged. Multiple-index assignment is outside this increment.

## Comment boundary correction

After multiple-index syntax was accepted, CheckerCommon reached a parser ambiguity at line 479:

```rascal
catch _: /* ignore when this fails */;
```

The parser also accepted the block comment as a regex expression.
The regex opener now excludes both comment openers. The existing line-comment exclusion remains in the same rule.
The pinned Rascal LAYOUTLIST definition requires layout to consume a following comment opener.
A reduced handler with this comment now matches the JVM.
No checker source or pinned snapshot changed. The temporary forest inspection test was removed.

## Reference and checks

Expression.Subscript in semantics/dynamic/Expression.java defines evaluation order and wildcard recognition.
RelationResult.java and ListRelationResult.java define selection, result types, and definedness.
The reference runner checks the pinned revision and evaluator class location.
Collection cases use Rascal equality. They do not compare set display order.
Rejected cases compare diagnostic kinds, source URIs, offsets, and lengths.

Executed commands:

```sh
python3 experiments/relation-selection/reference.py
cargo test --locked --release --test relation_selection --test relations --test relation_closure --test definedness_updates
cargo test --locked --release --test relation_selection --test regex --test exceptions
cargo test --locked --release --lib selectors_
cargo test --locked --release --lib stepped_ranges_and_optional_slice_bounds
cargo build --locked --release --example checker_probe
cargo build --locked --release --target wasm32-unknown-unknown --lib
node --check experiments/relation-selection/wasm.cjs
node experiments/relation-selection/wasm.cjs
cargo fmt --all -- --check
git diff --check
```

Thirty-five JVM observations match native Rust and production Wasm.
Twenty-one distinct focused native tests pass, including the selected parser tests.
After the comment correction, only relation_selection, regex, and exceptions were repeated.
The new interruption test measures a successful selection, then interrupts a later selection within its row loop.
It checks preserved key effects and recovery. Temporary investigation tests are excluded from the count.
No full suite, browser, gallery, deployment, or checker initialization ran.

## Limits

A single wildcard on a list relation remains explicitly unsupported.
The pinned ListRelationResult source dereferences its first key before its wildcard handling in this case.
That failure path is not part of the executed JVM corpus.
Untyped empty relations and complete nested-key source-range parity are outside these comparisons.
No new relation storage, index cache, or optimized query planner is introduced.

## Checker preparation

The unchanged original checker workspace was submitted to checker_probe in prepare mode.
The process had 90 million interruption polls, a 30-second timeout, and a 2 GiB address limit.
The final probe completed after 76,028,622 polls in about 16 seconds.
No static module source was missing.

CheckerCommon passes source preparation. The next gate is UnsupportedSyntax in RascalConfig.rsc, line 521, column 63.
The source contains a separated repetition type inside a concrete pattern hole:

```rascal
<{Expression ","}* arguments>
```

The diagnostic points to the opening brace. This form is the next source syntax requirement.
See checker-preparation.json for the exact command and diagnostic.
Preparation does not execute module initializers. Earlier native service blockers remain unresolved.
