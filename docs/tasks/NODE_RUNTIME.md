# General node integration

Date: 2026-11-09.
Scope: implement general nodes needed by Salix event record decoders.
The existing parser, evaluator, typed results, scope store, and collector remain in use.

Internal interfaces:

- `Value::Node` stores a name, positional children, and explicit keywords.
- `PatternKind::Node` retains a name pattern, positional patterns, and keyword patterns.
- `ResolvedPatternKind::Node` supplies those patterns to the existing matcher.
- Node slices return `list[value]`. Node index and keyword reads return `value`.

The coordinating contributor reviewed both delegated reports and their changes.
The reference runner records 89 outcomes and 15 exact diagnostic records.
The shared fixture selects 92 checks. It excludes seven additional Node library cases.
The fixture includes ten existing traversal observations that previously required unsupported general nodes.
The native comparison checks 14 language errors with exact source positions.
It records the indexed-assignment JVM failure separately.

The integration also supports typed node-name capture, fixed undeclared identifier prefixes, and constructor patterns on general nodes.
It retains ADT keyword defaults and the checked declaration error positions.
List element append and prepend follow the pinned ElementResult dispatch and declared types.
The coordinator added and executed nine further JVM observations for these cases.

Changed integration files: `src/command.rs`, `src/session.rs`, `src/session/functions.rs`, `src/session/matching.rs`, `src/session/patterns.rs`, and `src/session/traversal.rs`.
Changed value files: `src/value.rs`, `src/fields.rs`, `src/scopes.rs`, `src/collections.rs`, and `src/session/string_library.rs`.
Checks use `tests/nodes.rs`, `tests/node_values.rs`, `tests/node_reference.rs`, `experiments/nodes/`, `betterrascal/tests/nodes.cjs`, and both Wasm smoke entry points.
The browser checks exercise construction, patterns, updates, slices, traversal, and the Salix record shape.
Documentation and the LanguageExercise expected status record the new support.

Public Rust and browser request and response interfaces are unchanged.
No source loader, JSON decoder, browser callback handle, or DOM host is added.
Reference sources and revisions remain unchanged.

Remaining limits include general node ordering, additional Node exports, interpolated node-name patterns, and typed splice arguments in node patterns.
General-node indexed assignment reports an explicit diagnostic for the pinned JVM failure.
Slice replacement rejects integer bounds outside the supported reference range.
Salix still needs library functions and additional source support before its complete Counter module graph can load.

Executed checks:

- 381 native tests passed with all features.
- The shared node fixture passed 92 native and Wasm checks.
- BetterRascal Wasm passed 578 checks. The terminal Wasm passed 1,297 checks.
- Chromium passed 114 checks with no page errors.
- LanguageExercise passed 55 cases. It recorded 27 unsupported cases. All 82 native and Wasm outcomes match.
- Formatting and Clippy with all features passed.
- The pinned JVM runner matched 89 node observations and 15 diagnostic records.

The final default Wasm artifact has 2,068,853 bytes.
Both browser interfaces contain that artifact. The `browser-content` feature remains disabled in the build.
