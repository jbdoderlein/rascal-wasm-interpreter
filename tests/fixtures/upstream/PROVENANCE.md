# Upstream source fixtures

D28 confirms the source locations in this record.
Rust tests read the files from `stdlib/` and `libraries/salix/src/`.
The coordinator supplies these files and their licenses.
Do not create duplicate fixture copies in this directory.

The files must retain their original bytes and notices.
The hashes below describe the pinned upstream bytes.
No additional file from `rascal/test/` is required by the current Rust tests.

## Origins

| Repository | Origin | Revision |
| --- | --- | --- |
| Rascal | https://github.com/usethesource/rascal | `01991b1c25ea380044ce082eac799ac8ab44cccc` |
| Salix | https://github.com/jbdoderlein/salix-core | `3a803dfd11ede584201f43a741a9ef56b62da5c2` |

Rascal upstream paths use the `src/org/rascalmpl/library/` prefix.
Salix upstream paths use the `src/main/rascal/` prefix.

## Required files

| Owned path | Upstream path | SHA-256 |
| --- | --- | --- |
| `stdlib/lang/rascal/tests/functionality/Accumulating.rsc` | `src/org/rascalmpl/library/lang/rascal/tests/functionality/Accumulating.rsc` | `d3ab91390312f117a14201f5cb15f9255071c7b0e383bfbd8ecfdc8bc19e8fce` |
| `stdlib/lang/rascal/tests/functionality/Visit1.rsc` | `src/org/rascalmpl/library/lang/rascal/tests/functionality/Visit1.rsc` | `efd522b5f1ed2df642ea927c01eceba7e166fe3740c503e543f6b4f87a137e9c` |
| `stdlib/lang/rascal/tests/functionality/Assignment.rsc` | `src/org/rascalmpl/library/lang/rascal/tests/functionality/Assignment.rsc` | `9875e380257c6e69d7198daaeb757ce6407e11f4b96a6f5d5a93deab049de592` |
| `stdlib/lang/rascal/tests/functionality/Projection.rsc` | `src/org/rascalmpl/library/lang/rascal/tests/functionality/Projection.rsc` | `f802075807702208ccb721abf56d5f50949f5178e6726b1dddd0aa815511d769` |
| `stdlib/lang/rascal/tests/basic/Tuples.rsc` | `src/org/rascalmpl/library/lang/rascal/tests/basic/Tuples.rsc` | `113891134b02e4a7513913d498d4319ddf3289a67352ac117fead06b7d0622f3` |
| `stdlib/lang/rascal/tests/functionality/DataDeclaration.rsc` | `src/org/rascalmpl/library/lang/rascal/tests/functionality/DataDeclaration.rsc` | `51ec367f1e0b36ef6991799ffff9f20d08828c8e98c371a87f9ec0a7c4f47590` |
| `libraries/salix/src/salix/Node.rsc` | `src/main/rascal/salix/Node.rsc` | `6b5429c9bf76bdd6ea9c1cf38089d7a3e2a0a1ce1fb05d55b08b22f1b8f8ede3` |
| `libraries/salix/src/salix/Core.rsc` | `src/main/rascal/salix/Core.rsc` | `357b8ce17ab828d2594dcc00d119ab6202198ddd644b33fe4ceb07f7db1c07e1` |
| `libraries/salix/src/salix/HTML.rsc` | `src/main/rascal/salix/HTML.rsc` | `cacc6eed9e5333e7baf6fd3ae3af32da2a3ea2efa31e91aaaddefdd060b35081` |
| `libraries/salix/src/salix/App.rsc` | `src/main/rascal/salix/App.rsc` | `7a20a94712be9ee362785ce5b9b0277368c23fd30f277c86bfbd652a747f0e44` |
| `libraries/salix/src/salix/demo/basic/Counter.rsc` | `src/main/rascal/salix/demo/basic/Counter.rsc` | `53e38a46eef62fe8f5c576be08fe2e132c03ded47d35dee30581c1da8ec1bb9c` |
| `libraries/salix/src/salix/util/LCS.rsc` | `src/main/rascal/salix/util/LCS.rsc` | `4707b092960798e7024e1be3c37ca4499767701802f40c3d2684bd25c91703a6` |

## Consumers

`src/command.rs` includes the six Rascal files and five Salix files.
`tests/salix_node.rs` includes Salix `Node.rsc`.
`tests/relations.rs` includes Salix `util/LCS.rsc`.
`tests/json_library.rs` reads Salix `Node.rsc`, `Core.rsc`, and `HTML.rsc`.
The runtime read uses `CARGO_MANIFEST_DIR` as its root.

## Evidence boundary

Virtual source URIs identify source text supplied to the interpreter.
They do not require files at those URIs.
Archived JVM results and JSON module snapshots retain their original provenance.
The parser reference comments retain their upstream paths.
The language exercise uses its existing source copy and inventory under `experiments/`.
Its shared Rust support module does not read external files.

No runtime interface changes are required.
Run the full Rust tests after the coordinator supplies the owned files and updates `build.rs`.

## Change report

Changed files:

- `src/command.rs`: replace submodule include paths with owned source paths.
- `tests/salix_node.rs`: include the owned Salix Node source.
- `tests/relations.rs`: include the owned Salix LCS source.
- `tests/json_library.rs`: read owned Salix sources from the repository root.
- `tests/fixtures/upstream/PROVENANCE.md`: record origins, hashes, and check limits.

Checks executed:

- Inspected file reads and includes in 74 Rust files, including `src/command.rs`.
- Inspected the shared language exercise support module.
- Checked 112 literal includes. None targets either reference submodule.
- Checked all 12 upstream files against their pinned Git objects.
- Checked that `src/command.rs` contains only include path changes.

The 12 owned include targets were absent during the check.
All other literal include targets were present.
The coordinator must supply the 12 files before compilation.
The coordinator must also remove the build dependency on the reference checkouts.
No Cargo checks ran because the coordinator was changing `build.rs`.
No additional upstream fixture copies were necessary.

Suggested checks after the vendor files and build changes are ready:

```sh
cargo test --lib --tests
cargo test --lib --tests --all-features
```

Execute both commands after removal of the reference submodules.
These checks remain pending.

## Integration check on 2026-11-19

All listed owned files are now present. Their hashes match this record.
The reference submodules are removed. `build.rs` reads `stdlib/`.
All 551 all-feature native tests pass with the new source paths.
All 539 default-feature native tests pass after reference removal.
The clean source export passes offline Cargo checks for all targets and features.
The earlier pending statements describe the path audit before integration.
