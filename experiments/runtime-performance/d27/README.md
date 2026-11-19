# Borrowed argument and type checks

This checkpoint removes temporary argument/type wrappers without changing the type representation.
See [the implementation and results](../../../docs/BORROWED_TYPE_CHECKS.md).

`baseline` and `final` each contain three fresh native and JVM processes.
The same seven Content requests execute in each process.
All native replies match the pinned JVM event records.
The unprofiled `browser` record contains four answer changes in one fresh browser context.
Its `standalone-results.json` also records the broader actual SpaceTime interaction check.
`profiles` contains three later production Wasm CPU sampling runs. They do not contribute to unprofiled timing claims.

`reference/run.py` reproduces four valid pinned JVM wrapper cases and a separate bottom-signature observation.
The valid cases also run in both Wasm suites through `betterrascal/tests/type-call-borrowing.cjs`.
The raw intermediate bottom-signature equality test is not a source-language acceptance claim.

`verification.json` records the executed checks, exact commands, source hashes, and artifact hashes.
Native timing uses three fresh processes. Browser timing uses one fresh context.
These small samples support a targeted modest gain. They do not establish general Rascal throughput.
