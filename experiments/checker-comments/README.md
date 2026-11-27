# Comment boundaries in the source parser

The pinned Rascal grammar requires layout to consume a following comment opener.
See the `LAYOUTLIST` definition in `stdlib/lang/rascal/syntax/Rascal.rsc`.
The source parser now applies the same rule to `//` and `/*`.

The reachable forest for the original RascalConfig included a division expression that consumed the first slash of a line comment.
A regex consumed the second slash and extended into another comment.
This gave the else block a second parse and let a function span the next declaration.
The reduced CheckerComments fixture reproduced the ambiguity before the fix.
The fixture checks both branches, a call across function boundaries, division followed by a block comment, and regex matching.

Run these checks from the repository root.

```sh
python3 experiments/checker-comments/reference.py
cargo test --locked --release --lib command::tests
cargo test --locked --release --test module_preparation --test regex --test memo
```

Two JVM cases, 81 source parser tests, and 12 focused integration tests passed.
The reference runner uses Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
The checker preparation record gives the result for the original workspace.

The 90 million poll probe passed RascalConfig and stopped at the poll limit in CollectStatement.
The extended probe reached the 3 GiB address limit with 125 million polls available.
An isolated probe of the unchanged CollectStatement source reached the same address limit with 35 million polls available.
Both allocation failures requested 1,912,602,640 bytes.
The allocation failures leave the next language diagnostic unknown.
