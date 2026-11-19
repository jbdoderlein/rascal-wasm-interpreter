# Concrete patterns and fixed schemas

D25 reuses successful concrete patterns through a bounded session cache.
D26 borrows a fixed built-in schema table for read-only lookups.
Both changes retain the dynamic module and grammar behavior.

The `patterns` directory records D25 before D26.
The `final` directory records both changes.
Each contains three fresh native and JVM processes with seven Content requests per process.
The D24 baseline is in `../d24/shared`.
Native and JVM runs execute sequentially. No other project tests, builds, or profilers run during these timing runs.
The JVM result varies substantially between these small fresh-process batches. Inspect all samples before interpreting its ratio.

The `pattern-browser` and `final-browser` directories contain unprofiled browser timing records.
Each uses a fresh context and four answer changes.
The final actual SpaceTime browser check also exercises trace selection, Go live, Pause/Run, and close.
The `final-profiles` directory records three later CPU sampling runs.
Profiled runs are not used for the unprofiled timing claims.

The pattern-only checkpoint passed 546 native tests.
The combined checkpoint passed 547 native tests and both production Wasm suites.
The final borrow cleanup passed the focused reification tests and retained identical Wasm bytes.
The verification record gives exact commands, hashes, reply comparisons, and limits.

See [pattern reuse](../../../docs/CONCRETE_PATTERN_REUSE.md), [fixed schemas](../../../docs/BUILTIN_SCHEMA_REUSE.md), and [the combined report](../../../docs/PATTERN_SCHEMA_PERFORMANCE.md).
