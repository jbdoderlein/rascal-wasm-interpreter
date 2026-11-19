# Fixed built-in schema reuse

Date: 2026-11-18.
Decision: [D26](DECISIONS.md#d26-fixed-built-in-schema-reuse), confirmed by the user.

The built-in reification definitions are fixed Rust data.
The previous `schemas()` call rebuilt their map, constructor fields, and recursive type values on each call.
Constructor lookup repeatedly used this function to recognize built-in schema constructors.
The [interpreter profiles](INTERPRETER_COSTS.md) identified this work inside name and type processing.

`schemas()` now returns a borrowed immutable table initialized once through `std::sync::OnceLock`.
Read-only constructor checks and native type-schema calls use that table directly.
Session creation, reset, and module graph initialization clone it when they require a mutable type store.
Reification import clones constructor data into bindings with the current scope and source.
No user declaration or closure is stored in the fixed table.

The implementation changes no public API, dependency, binding protocol, or supported language semantics.
Different sessions can extend their local datatype stores without modifying the fixed definitions.
Reset restores the original session definitions.
The added regression exercises extension of `Symbol`, a later fresh session, and reset.
The existing reification, private type, imported constructor, and module tests remain required checks.

This change does not add general memoization or a cache of user module bindings.
It does not change overload ordering or permit omission of runtime type checks.

See [the measured results](PATTERN_SCHEMA_PERFORMANCE.md) for the isolated pattern checkpoint, combined checkpoint, profiles, and verification records.
