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

## Whitespace and parser memory

The pinned source grammar also consumes consecutive whitespace. The command and module parsers now apply that rule to their supported whitespace characters. Header discovery still permits an unfinished body.

Temporary profiling identified the parser's state deduplication set as the main source of growth. At a checkpoint, the original parser retained 4,194,304 scheduled states. Only 616 items remained in its queue. Most states came from expressions. The failing allocation size matches a resize of the 56-byte item set. The earlier backtrace located the failure inside parser expansion.

With the same 3 GiB address cap, the original parser aborted on the isolated CollectStatement module. The updated parser finished source parsing in about 2.8 seconds and used 998 MiB of peak resident memory. The full workspace probe reached the missing `Location::relativize` binding in about 20.4 seconds and used 1,137 MiB. The checker did not execute. Memory use remains high for both inputs.

The [preparation record](whitespace-preparation.json) includes the final probe limits and results. For the workspace, use `checker_probe prepare` with the existing checker workspace and a 90 million poll limit. For the isolated probe, make CollectStatement the only source in the workspace and use 35 million polls. Use GNU time to measure peak resident memory.
