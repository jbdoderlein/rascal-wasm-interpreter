# Parsed module and header cache

Date: 2026-11-18.
Status: implemented and reviewed. Parser and public session checks pass in the integrated runtime.

## Authorization and scope

D23 records user confirmation before this implementation started.
This task implements only parsed module and header reuse.
It does not change runtime value storage or parser continuations.

Changed files:

- `src/command.rs`
- `tests/module_parse_cache.rs`
- `docs/tasks/MODULE_PARSE_CACHE.md`

## Implementation

Each `CommandParser` owns a cache through `RefCell`.
The cache retains at most 64 source entries.
Each entry contains the exact URI, exact text, optional valid header, and optional successful module AST.
The header and AST share one source-text copy.
The cache removes the oldest inserted entry when a new source exceeds the limit.
Cache hits do not change insertion order.
This limit bounds entry count. It does not impose a byte limit on individual sources or ASTs.

A different text for the same URI removes the previous entry before parsing.
Only a valid header or successful AST creates a new entry.
Invalid syntax, ambiguity, unsupported AST conversion, and interruption do not create cached results.
A valid header can remain cached when its module body is invalid.

Both entry points check interruption before cache access.
Both entry points check interruption after they clone a cached result.
No interrupt callback executes while the cache holds a `RefCell` borrow.
Failed parses retain the existing diagnostic path and source positions.
An interrupted cache hit identifies the requested source at offset zero.

Preparation and final loading already use the same parser instance.
They now reuse results without changes to the module loader.
The cache stores syntax data only. It stores no module scopes, initialized values, or compiled user grammars.
Runtime grammar declarations still execute during loading.
Session reset can retain these pure parse results through the existing parser instance.
Reset still discards runtime state through the existing session reset path.
Parser destruction releases the cache. No persistent storage is used.

## Interfaces

`parse_module` and `module_header` retain their signatures and `&self` receivers.
`parse_module` still returns an owned `Module`.
Cache hits clone the retained AST.
No shared runtime types, public interfaces, dependencies, or protocol fields change.

## Executed checks

The repository test build encountered the expected errors from the concurrent Value conversion.
It did not produce an executable test binary.
No runtime files were changed to address those errors.

An isolated parser harness resides at `/tmp/module-parse-cache-5fdd_hfs`.
It copies the actual command parser, parser engine, grammar, forest, restrictions, source, diagnostics, and native declaration bindings.
It uses the actual grammar-module implementation and reference fixtures.
It supplies only the unused runtime `SyntaxType` interface and the existing `Type::unlabel` method separately.
The command parser does not construct runtime syntax types.
This harness does not verify evaluator or session behavior.

Executed commands:

```sh
cargo test --manifest-path /tmp/module-parse-cache-5fdd_hfs/Cargo.toml command::tests -- --nocapture
cargo test --manifest-path /tmp/module-parse-cache-5fdd_hfs/Cargo.toml module_parse_cache -- --nocapture
rustfmt --edition 2021 --check src/command.rs tests/module_parse_cache.rs
```

The command-parser run passed 79 tests before the fourth cache test was added.
The subsequent cache run passed all four cache tests.
The checks cover reuse, exact source identity, text replacement, eviction, cancellation, failed-parse retries, and Unicode error positions.
The small reuse case reduced module interrupt checkpoints from 4,192 to 2.
It reduced header interrupt checkpoints from 328 to 2.
These counts measure avoided parser work. They are not elapsed-time measurements or application speedup claims.

## Remaining checks and review

The new public tests cover repeated preparation, final loading, transactional reload, cancellation, invalid-source positions, runtime grammar replacement, and reset.
They require execution after the concurrent Value conversion compiles.
The coordinator must review these changes before integration.

Suggested integration command:

```sh
cargo test --test module_parse_cache --test modules --test module_preparation --test module_dependencies --test runtime_grammar
```

Native, Wasm, and pinned JVM application measurements remain coordinator work under D23.
This task adds no language features and identifies no new unsupported language cases.
No commit was created.

## Integration verification

The coordinator reviewed the cache and ran the public tests after shared value storage compiled.
`module_parse_cache`, `modules`, `module_preparation`, `module_dependencies`, and `runtime_grammar` passed.
The complete native release run passed 540 tests with all features enabled.
This includes the four private cache tests and two public cache tests.
