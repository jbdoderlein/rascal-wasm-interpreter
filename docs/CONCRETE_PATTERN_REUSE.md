# Prepared concrete pattern reuse

Date: 2026-11-18.
Decision: [D25](DECISIONS.md#d25-prepared-concrete-pattern-reuse), confirmed by the user.

## Implementation

The session retains successful preparations of concrete syntax patterns.
A hit returns the structural pattern and its resolved syntax type.
It avoids grammar construction, priority/associativity restriction preparation, template parsing, and structural pattern preparation.
It does not store a match result or the values of captured variables.
Each match still binds the current input values.
Concrete expression evaluation retains its existing path.

An entry requires all these keys to match:

- The source object and source span.
- The immutable shared grammar snapshot.
- The resolved outer syntax type.
- The fragment text, capture names, and resolved hole types.

Alias/type resolution still occurs before lookup.
Invalid templates retain the original diagnostic order.
Errors and interrupted preparations are not stored.
Hits check interruption before returning the prepared pattern.
The cache holds at most 256 entries with FIFO eviction. Reset clears it.

The source and grammar references keep their identities valid while an entry exists.
A grammar mutation uses the existing shared metadata write path and creates a different snapshot.
A reload creates new source objects. Retained closures keep their previous sources and grammar snapshots.
Old and new entries can coexist within the fixed bound.
The cache contains syntax-tree data and structural bindings. It does not introduce new closure ownership edges.

Snapshot identity is a conservative key.
Equivalent separately assembled grammar environments can miss the cache.
In particular, REPL environment assembly can create another equivalent snapshot between commands.
Repeated calls within a snapshot still reuse preparations.
Module functions and retained Salix callbacks use their defining module snapshots.
The implementation does not add a grammar fingerprint or assume that grammar definitions are immutable forever.

## Semantic checks

The existing concrete syntax, dynamic grammar, private type, module reload, exception, and interruption checks remain required.
The pinned concrete application matcher remains the semantic reference.
See `rascal/src/org/rascalmpl/interpreter/matching/ConcreteApplicationPattern.java`.
This optimization does not extend supported Rascal syntax.

The added regression tests check:

- A repeated module pattern requires fewer evaluation checkpoints after preparation.
- Different input trees produce current capture values through the same prepared pattern.
- A changed module grammar gives new captures. A retained function still uses its old grammar.
- A failed initializer keeps the valid old and new groups intact.
- Reset permits a fresh module load.
- An interrupted loop with reused patterns preserves completed writes and permits later commands.

The tests check interruption/error kinds and source locations.

## Pattern-only checkpoint

All 546 native tests pass before the fixed-schema change.
The selected native first-answer median is 26.98 ms across three fresh processes.
The preceding D24 median is 36.81 ms.
The actual browser answer callbacks take 36.72, 34.73, 37.19, and 37.09 ms in the pattern-only timing run.
The D24 timing run recorded 47.09, 46.50, 61.98, and 57.93 ms for that sequence.
These browser runs contain one fresh context each. They are regression measurements, not a stable throughput estimate.
All seven native replies still match the pinned JVM event records in all three processes.

The later fixed-schema checkpoint measures the additional change separately.

See [the combined measured report](PATTERN_SCHEMA_PERFORMANCE.md) for the final schema follow-up and verification records.
