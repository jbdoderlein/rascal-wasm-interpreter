# SpaceTime event comparison

Build the standalone example and run `node experiments/spacetime-ql/standalone.cjs` first.
Then run `python3 experiments/spacetime-ql/events/run.py`.
The runner uses the pinned JVM harness from `experiments/reference/build`.

The sequence covers boot, initialization, an answer, trace selection, Go live, Pause, and Run.
The native probe executes all seven requests. The browser record contains the five event callbacks after initialization.
Compare HTML attributes and selected map/set payload fields without iteration order.
Preserve all other list order, handler IDs, text, and patch positions.

`--backend jvm`, `native`, or `compare` runs one stage.
`comparison.json` records revisions, source hashes, the Wasm hash, and results.
Passing this sequence does not establish draft editing, state editing, or complete SpaceTime support.
