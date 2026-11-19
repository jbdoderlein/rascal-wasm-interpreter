# Runtime grammar probes

Date: 2026-11-06. Scope: parser feasibility only.
This experiment does not select a production dependency or architecture.
All project changes remain in this directory.

## Sources and candidate selection

The package versions below were available during this study.
`Cargo.lock` records the complete dependency graph and checksums.

| Candidate | Source inspected | Result of the source review |
| --- | --- | --- |
| Earlgrey 0.4.1, MIT | [Package](https://crates.io/crates/earlgrey/0.4.1), [source](https://docs.rs/crate/earlgrey/0.4.1/source/src/earley/), [repository](https://github.com/rodolf0/tox/tree/master/earlgrey) | Runtime `GrammarBuilder`, character predicates, chart backpointers, and tree enumeration. Selected for probes. |
| Earley Omnitool 0.0.6, MIT/Apache-2.0 | [Package](https://crates.io/crates/earley-omnitool/0.0.6), [source](https://docs.rs/crate/earley-omnitool/0.0.6/source/src/), [repository](https://github.com/pczarn/gearley) | Runtime grammar conversion, incremental recognition, and packed forest traversal. Selected for probes. |
| Gearley 0.0.4 | [README](https://docs.rs/crate/gearley/0.0.4/source/README.md), [manifest](https://docs.rs/crate/gearley/0.0.4/source/Cargo.toml) | Earlier related package. Omnitool uses the same repository and newer package dependencies. Not executed. |
| Earley 0.1.0 | [README](https://docs.rs/crate/earley/0.1.0/source/README.md) | The author states: “Do not use.” Not executed. |
| EarleyBird 0.1.0, Git commit `e917d63d09319ddcaf257d26742535c7fb01d35e` | [README](https://github.com/mdubinko/earleybird/blob/e917d63d09319ddcaf257d26742535c7fb01d35e/README.md) | Runtime ixml implementation. The README documents one retained derivation and an ambiguity flag. Alternative trees need more work. Not executed. |
| Parol 5.0.4 | [README](https://docs.rs/crate/parol/5.0.4/source/README.md) | LL(k)/LALR(1) generator. The documented generated-parser path does not establish a runtime generalized forest engine. Not executed. |
| Rustemo 0.9.1 | [README](https://docs.rs/crate/rustemo/0.9.1/source/README.md) | LR/GLR generator with forest support. Runtime tables or an adaptation may be possible. This study did not test them. |

Omnitool uses `cfg 0.6.1` for grammar construction in these probes.
Its [grammar transforms](https://docs.rs/crate/earley-omnitool/0.0.6/source/src/grammar.rs) remove null rules before recognition.
The probe follows the package's `tests/helpers/parse.rs` and `simple_evaluator.rs` forest protocol.
It supplies `NullOrder`, marks the finished root, and then evaluates the forest.
The adapters use runtime rule vectors. They do not generate Rust code.

## Reference scope

The inspected Rascal revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
These sources define the comparison cases:

- [LeftRecursion.java](../../../rascal/test/org/rascalmpl/test/parser/LeftRecursion.java): `S -> A`, `A -> A a | a`, input `aaa`.
- [Ambiguous1.java](../../../rascal/test/org/rascalmpl/test/parser/Ambiguous1.java): `S -> A | a`, `A -> a`, input `a`.
- [CycleEpsilon.java](../../../rascal/test/org/rascalmpl/test/parser/CycleEpsilon.java): `S -> A`, `A -> A A | empty | a`.
- [ExpressionGrammars.rsc](../../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/tests/ExpressionGrammars.rsc): layout, priorities, associativity, and restrictions.

The links above describe reference source. This experiment did not execute the JVM.
The parent task supplies the JVM baseline.
These Rust probes test small CFG cases. They do not execute Rascal grammar declarations.

## Observations

`rN(...)` identifies rule N in the fixture vector, starting at zero.
Quoted leaves preserve input characters. Tree strings are sorted before comparison.
`null(X)` records an Omnitool nulling handle. It does not claim a complete Rascal production tree.

| Case | Earlgrey | Omnitool |
| --- | --- | --- |
| Direct and indirect left recursion | Accepts. Small tree structure matches the expected shape. | Accepts. The same structures match. |
| `E -> E + E | n`, input `n+n+n` | Two distinct tree structures remain visible. Optimized enumeration contains duplicates. | Two trees with distinct structures. |
| Reference ambiguity | Both finite alternatives remain visible. | Both finite alternatives remain visible. |
| One empty rule | Accepts and returns `r0()`. | Accepts and returns `null(S)`. |
| Nullable rule before a terminal | Accepts empty and present branches. | Accepts both. The empty branch uses `null(A)`. |
| Two finite empty alternatives | Returns two distinct trees. | Recognition finishes. `mark_alive` panics before evaluation. |
| Explicit character layout | Accepts and preserves spaces in the tree. | Accepts and preserves spaces. Null layout tails use nulling handles. |
| Precedence and associativity | Layered CFG gives the expected structure. Optimized enumeration can duplicate trees. | Layered CFG gives the expected structure. |
| Invalid input and incomplete input | Rejects both with the same general error. No location. | Rejects both. Adapter reports the failed character or EOF. |
| Unicode failure location | No location in the error. | For `é?`, adapter reports character 1 and byte 2. |
| Grammar from runtime text | Accepts `ab` and `λx` without recompilation. | Accepts both without recompilation. |
| Recursive nullable grammar, empty input | Recognition finishes. `eval_all` exceeds two seconds in debug. Release reaches the memory limit. | Recognition finishes. `mark_alive` panics. |
| Recursive nullable grammar, input `a` | Recognition finishes. `eval_all` exceeds two seconds in debug. Release reaches the memory limit. | Debug exceeds two seconds before the recognition marker. Release reaches the memory limit. Exact internal phase is unresolved. |

The cycle fixtures use `A -> A A | empty | a`.
A direct unit self-cycle was not tested here.
Each native process has a two-second limit and a 512 MiB address-space limit.
The observation runner records failures. Its own zero exit code does not mean all cases passed.

### Forest access and failure scope

Earlgrey exposes parse roots through `ParseTrees.0` and public fields on inferred span types.
Each span has rule, dot, start, end, and a `sources()` method.
See [parser.rs](https://docs.rs/crate/earlgrey/0.4.1/source/src/earley/parser.rs), [spans.rs](https://docs.rs/crate/earlgrey/0.4.1/source/src/earley/spans.rs), and [trees.rs](https://docs.rs/crate/earlgrey/0.4.1/source/src/earley/trees.rs).
The `SpanSource` variants reside in a private module without a public re-export.
A supported external visitor would need a re-export or another upstream interface change.
A cycle-aware UPTR converter could inspect this graph instead of calling `eval_all`.
That converter must preserve cycles, production identity, alternatives, and locations.
This possibility remains untested. The traversal limit does not show recognition failure.

Optimized Earlgrey returns duplicate tree structures in these cases.
The Wasm expression case returns five raw trees with two distinct structures.
The Wasm precedence case returns two raw trees where one tree is expected.
A Rascal ambiguity set can remove equal alternatives if all required information remains intact.
Duplicates alone do not show lost semantic alternatives.
The probe retains raw counts and reports the mismatch. It does not silently remove duplicates.
The cause and completeness of larger forests remain unresolved.

The Omnitool backtrace enters `Bocage::mark_alive`, then `BitVec::set`.
The bounds failure occurs before the adapter's `evaluated[index]` access.
See [bocage/mod.rs](https://docs.rs/crate/earley-omnitool/0.0.6/source/src/forest/bocage/mod.rs), lines 85–100.
This result concerns the tested default forest protocol. It does not exclude a repaired or custom forest.
Nulling handles also need production reconstruction before they can represent full UPTR values.

Omnitool supplies input progress. The probe adds `probe://input` and character-to-byte mapping.
The crate does not supply those source identities or byte positions in a diagnostic.
Line and column mapping, expected terminals, and successful-tree source metadata remain untested.

### Wasm and Node

The release library compiles for `wasm32-unknown-unknown`.
Node 24.11.1 instantiates it with zero imports.
The saved module is 323062 bytes. This is a combined experiment artifact, not a product size estimate.
The Node script calls exported tree-count probes and supplies runtime Unicode terminals.
Both engines accept host-supplied `a`, `λ`, and `🦀`.
The script confirms the Omnitool empty-alternative trap in a separate instance.
It exits 1 for two Earlgrey raw-count mismatches. These failures remain explicit.
No browser, DOM, worker, cancellation, or browser memory test ran.

## Checks executed

Toolchain: Rust/Cargo 1.89.0. Native target: `x86_64-unknown-linux-gnu`.
The Wasm standard library was installed with `rustup target add wasm32-unknown-unknown`.
Run these commands from the repository root:

```sh
cargo fmt --manifest-path experiments/parser-candidates/Cargo.toml
cargo test --locked --manifest-path experiments/parser-candidates/Cargo.toml
cargo build --locked --manifest-path experiments/parser-candidates/Cargo.toml
python experiments/parser-candidates/run-probes.py
cargo test --locked --release --manifest-path experiments/parser-candidates/Cargo.toml
cargo build --locked --release --manifest-path experiments/parser-candidates/Cargo.toml
python experiments/parser-candidates/run-probes.py --release
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path experiments/parser-candidates/Cargo.toml
node experiments/parser-candidates/wasm-smoke.cjs
RUST_BACKTRACE=1 experiments/parser-candidates/target/debug/parser-candidate-probes omnitool empty-alternatives
cargo tree --locked --manifest-path experiments/parser-candidates/Cargo.toml --depth 1
```

Saved observations: `native-results.txt`, `release-results.txt`, and `wasm-results.txt`.
Saved test output: `debug-test-results.txt` and `release-test-results.txt`.
Debug: four tests passed. Release: three passed and the Earlgrey tree test failed.
Earlier release runs also failed the Earlgrey precedence count. Counts varied between runs.
The tests compare tree structure, not only recognition. They retain the exact expected alternative counts.

Package review used `cargo search` and `cargo info` for the candidates above.
`cargo info earleybird` found no registry package. GitHub API and pinned raw files supplied its source evidence.

## Recommendation and remaining gaps

Keep both crates as feasibility evidence. Neither tested path supplies complete Rascal tree behavior without adaptation.
Earlgrey provides the simpler chart for a separate cycle-aware conversion study.
Omnitool provides incremental progress and packed alternatives, but its nulling forest needs investigation.
Do not treat these results as proof that either crate cannot be repaired.
Compare these adaptation costs with the parent's source-informed SGTD runtime study before architecture approval.
No production dependency, grammar format, or shared engine decision follows from this experiment.

Declared Rascal priorities and associativity were not implemented. The probes use equivalent small layered CFG examples only.
Lexical follow restrictions, longest match, exclusions, grammar imports, and concrete holes remain untested.
Character input avoids an external lexer. This does not establish all scannerless Rascal behavior.
There is no UPTR conversion, typed tree API, complete source mapping, or ambiguity-policy implementation.
Performance scaling and retained memory remain unmeasured.
No shared production interface changed.
