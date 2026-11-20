# Constructor keyword reification

Current integration checkpoint, 2026-11-20: the production runtime now completes Meta Logo boot and initialization.
Its browser slider updates both SpaceTime traces. The approved guard is 96 calls.
The earlier 64-call failure below records the bounded study before this integration.

Date: 2026-11-20.

## Result

Multiple constructor keyword fields now have the pinned Java 11 list order
for the supported declaration forms. The ordering code is private to reification.
No general map implementation or type checker was added.

The actual prepared MetaLogo factory passes in a temporary integration build.
It creates `content("MetaLogo", ...)` after reifying `STModel` and its reachable
`DSLContract` definition. The previous multiple-keyword restriction is removed.

The `/` boot request then fails with `ResourceLimit` in `salix::Core`, line 179,
offset 5423, length 5. The message is:
`The evaluator permits at most 64 nested function calls.`
Initialization was not reached. This report does not claim a complete MetaLogo boot.
The call limit is outside this task's scope.

## Interface and coordinator action

`ConstructorFields` now has `common_keywords: usize`.
The keyword vector starts with that many common ADT keywords.
`declare_data` records `common.len()`. Schema constructor installation retains
this count in `Constructor.common_keywords`.

Six initializers outside the assigned write scope need the new field:

- `src/session/content.rs`: one initializer, value `0`.
- `src/session/exceptions.rs`: one initializer, value `0`.
- `src/session/parse_tree.rs`: one initializer, value `keywords.len()`.
  Both `parseError` and `src` are common ADT keywords.
- `src/session/salix_libraries.rs`: three initializers, value `0`.

The exact edits are in `reification-initializers.patch`.
They were not applied to the original worktree.
The current worktree's `cargo check --locked --all-features` therefore fails
with six missing-field errors until the coordinator applies those edits.

Verification used `/tmp/rascal-reification-check-jzdc28z3`.
This directory contains copied Rust sources with the initializer patch applied.
Its fixtures, library sources, and generated gallery workspace refer to this project.
The original files outside the assigned scope were not changed.

## Reference behavior and supported cases

`TypeStore.getKeywordParameters`, at line 833 in the inspected vallang source,
creates a Java `HashMap`. It copies constructor keywords first, then common
ADT keywords, then maps from imported stores.
`ConstructorType.asProductions`, at line 152, iterates the resulting keys.
It inserts each keyword at the front of the output list.

The implementation reproduces Java string hashing over UTF-16, hash spreading,
list-bin insertion, bucket growth, stable bucket splitting, and `putAll` sizing.
It builds each declaration map before it copies that map into the result.
This step matters at capacity boundaries. A twelve-entry source map has
16 buckets, but its fresh `putAll` destination has 32 buckets.
It reverses the final key iteration to reproduce the output list.

The supported metadata retains one declaration's common/local boundary.
An ordinary import of that declaration retains its metadata.
The comparisons check the complete `.definitions` map with Rascal equality.
Map order and constructor-alternative set order are not compared by display.
Keyword list order is compared exactly.

The reduced cases cover:

- The eleven keyword names from the actual `DSLContract`.
- Equal Java string hashes and collisions within a bucket.
- Common and constructor keywords, including collisions between the groups.
- Map sizes 12, 13, 24, and 25, plus mixed common/local capacity changes.
- Nine and ten colliding keys, which grow small tables before tree conversion.
- Generic ADTs, recursive ADTs, and function fields with open type parameters.
- Defaults that would fail if evaluated during reification.

Two cases remain explicitly unsupported in Rust:

- Eleven colliding keys require a Java tree bin. Tree conversion can change
  the root's position in the iteration list. The reifier returns
  `UnsupportedOperation` instead of an approximate order.
- Common keywords spread across separate declarations require more type-store
  provenance. Such declarations mark the existing `reification_incomplete`
  flag. Reification returns `UnsupportedOperation` instead of incomplete definitions.
  This also covers separate common-keyword declarations without constructors.

Both cases succeed in the pinned JVM. They are recorded with category
`unsupported-in-rust`. The Rust regression checks their messages and source ranges.
The incomplete-definition message now applies to both native and source datatypes.

The source and runtime artifact hashes are in `reification-provenance.json`.
The reference runner checks that the evaluator class comes from the pinned build.
It also rejects module-load errors reported through the evaluator's error stream.

## Executed checks

`python3 experiments/spacetime-dsls/reification-reference.py`
passes all 18 JVM checks. Rust matches 16 commands and explicitly rejects
the two unsupported cases described above.

In the temporary integration source copy:

```sh
cargo test --locked --all-features --test dsl_reification --test type_reification --test fields --test dsl_generics
cargo test --locked --all-features --lib reification
cargo build --locked --release --all-features --example workspace_probe
```

All eight integration tests and all twelve selected unit tests pass.
The release build passes.

The temporary release probe executed the actual workspace:

```sh
/tmp/rascal-reification-check-jzdc28z3/target/release/examples/workspace_probe examples/spacetime-dsls/generated/MetaLogo.json 'main();' --content
```

Its factory success and subsequent boot failure are in
`reification-metalogo-results.json`.

`rustfmt --check` and `git diff --check` pass for the changed Rust files.
Wasm and browser execution were not checked.

## Changed files

- `src/reification.rs`: keyword ordering, explicit tree-bin rejection,
  incomplete-definition diagnostic, and updated unit fixtures.
- `src/fields.rs`: common-keyword count and updated unit fixtures.
- `src/session/declarations.rs`: retain common-keyword provenance and reject
  reification when common declarations require unrepresented store information.
- `tests/dsl_reification.rs`: supported definitions and unsupported diagnostics.
- `experiments/spacetime-dsls/reification-modules/KeywordDefinitions.rsc`:
  reduced declarations.
- `experiments/spacetime-dsls/reification-cases.json`: comparison cases.
- `experiments/spacetime-dsls/reification-reference.py`: JVM runner.
- `experiments/spacetime-dsls/reification-reference-results.json` and
  `reification-reference.log`: JVM results.
- `experiments/spacetime-dsls/reification-provenance.json`: source and runtime hashes.
- `experiments/spacetime-dsls/reification-initializers.patch`: coordinator edits.
- `experiments/spacetime-dsls/reification-check-workspace.json`: verification location.
- `experiments/spacetime-dsls/reification-metalogo-results.json`: actual application result.
- `experiments/spacetime-dsls/reification-report.md`: this report.

The earlier SSLogo keyword inference correction and constructor origin metadata
remain in place. No commit was made.
