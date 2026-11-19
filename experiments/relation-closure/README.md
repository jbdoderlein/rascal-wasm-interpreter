# Relation closure comparison

The [closure report](../../docs/RELATION_CLOSURE.md) defines the semantics and limits.
`cases.json` and `results.json` contain 37 pinned JVM observations, including expected failures.
Native and Wasm compare unordered results through Rascal equality.
Ordered list results are compared directly.

The `nativeError` field records the existing `Ambiguous` to `Ambiguity` diagnostic mapping.
The Wasm probe also checks interruption, the row limit, unchanged input, and retained session bindings.
`environment.json` records source and Wasm hashes.

Run the commands in the linked report after building the runtime.
No reference source or submodule revision is changed by this increment.
