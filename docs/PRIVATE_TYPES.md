# Private type declarations

Implemented: 2026-11-17.

The module loader now accepts `private alias` and `private data` declarations.
It uses the existing alias tables, datatype stores, module environments, and scope collector.
The change removes the two explicit unsupported-syntax checks.
It does not change private function or variable visibility.

The pinned interpreter registers these types without a privacy restriction.
The checked types and constructors remain accessible through imports, qualified names,
and module extension. Generic aliases and generic ADTs follow the same rule.
See [the JVM study](tasks/PRIVATE_TYPES_REFERENCE.md) for source references and exact observations.

## Verification

- The pinned JVM study passes 42 cases: 33 successful results and nine expected errors.
- `tests/private_types.rs` and the private-types Wasm probe pass the same 42 cases.
  They compare values, error classes, and diagnostic source URIs.
  The four undeclared-variable errors also match JVM offsets and lengths.
- Two module tests cover forward aliases, generics, constructor access, reification,
  retained functions after replacement, and failed-reload preservation.
- The full native suite passes 517 tests before addition of the shared 42-case integration test.
  That integration test passes separately.
- The terminal Wasm suite passes 2,323 checks. BetterRascal passes 1,603 checks.
  Both use `BROWSER_SALIX_EXPECTED=1` with the `browser-salix` build.
- Three original Layout comparisons pass in the JVM, native Rust, and Wasm.
  The runtime copy omits only the user-approved memo annotation.
  These checks cover columns, branch lanes, and a single-node position.
- The complete 33-module SpaceTime group loads in native Rust and Wasm.
  Both stop during application construction at file-based parsing in Base, offset 535.

## Diagnostic limit

Five existing type-mismatch paths identify a narrower expression than the JVM.
The integration checks compare their error classes and source URIs, not exact spans or messages.
This increment does not correct these general diagnostic differences.

| Case | Runtime offset, length | JVM offset, length |
| --- | --- | --- |
| `alias-wrong-value` | 12, 7 | 8, 11 |
| `generic-alias-wrong-value` | 16, 9 | 11, 14 |
| `private-data-wrong-value` | 13, 1 | 9, 5 |
| `bad-alias-function-call` | 63, 7 | 33, 38 |
| `bad-data-function-call` | 62, 1 | 32, 32 |

The runtime does not substitute a value for any of these errors.

## Reproduce

```sh
python3 examples/spacetime-ql/prepare.py
python3 experiments/spacetime-ql/private-types/run.py
python3 experiments/spacetime-ql/private-types/run-layout.py
cargo test --release --locked --all-features --test modules --test private_types
bash scripts/build-repl.sh --features browser-salix
node experiments/spacetime-ql/private-types/wasm.cjs
python3 experiments/spacetime-ql/private-types/run-layout-runtime.py
```

The next resource interface is confirmed in [D21](PROJECT_RESOURCES.md).
Implementation starts with an independent browser capability probe.
