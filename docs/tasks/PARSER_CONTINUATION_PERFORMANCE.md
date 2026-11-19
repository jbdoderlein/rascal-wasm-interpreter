# Parser continuation performance

Date: 2026-11-18.
Status: implemented. The coordinating contributor reviewed the prefix representation and public interface.
The parser file is stable for full native and Wasm comparisons.
D23 and the bounded task authorize this internal change.

## Changed files

- `src/parser.rs`: intern continuation prefixes within each parse.
- `docs/tasks/PARSER_CONTINUATION_PERFORMANCE.md`: record the interface, checks, source hashes, timings, and limits.

This task changed no other repository source, grammar, test, or reference file.
It added no source cache. It made no commit.
Only `rustfmt --check src/parser.rs` ran. No global format command ran.
Temporary test crates and measurement files remain outside the repository.

## Internal interface

The proposal used private `PrefixId(usize)` values. The implementation follows that proposal.
ID zero identifies the empty sequence.
Each other ID identifies one `(previous_prefix, NodeId)` pair in a per-parse vector.
A hash table interns these pairs. Equal ordered sequences therefore receive the same ID.
`Item.children` now stores this ID. `Item` implements `Copy`.
Scheduling, waiting, and propagation copy fixed-size records.
`extend_prefix` appends one child with one hash-table entry operation.
`children` reconstructs the ordered `Vec<NodeId>` when `reduce` creates a forest alternative.

The public parser, grammar, forest, and error interfaces do not change.
There are no cross-file interface changes for the value or command-cache work.
The prefix vector and its table belong to one `Parser`. They are discarded after success or failure.
The returned forest retains its existing owned child vectors.

## Behavior and reference

The old `Item` identity included the complete ordered vector of node IDs.
The new identity replaces only that vector with its canonical prefix ID.
The empty sequence has one ID. Each extension interns the previous ID and the next node ID.
Thus, equal prefix IDs represent exactly equal ordered node sequences.
Hash collisions still use full pair equality. They cannot merge different sequences.
The prefix links always refer to earlier entries. Forest cycles still use their original shared node IDs.

Call keys still include the restriction context.
Conditions still run before extension. Production priorities and forbidden-child checks retain their existing paths.
Late continuations still receive all previous results, including nullable results.
Parents still refer to shared result nodes when later alternatives arrive.
The agenda, failure collection, and interrupt checkpoints retain their existing paths.
Reconstruction uses an iterative walk. It does not traverse child forests.

Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
`rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java`, `updateEdges`, links results to stored prefixes.
`rascal/src/org/rascalmpl/parser/gtd/result/struct/Link.java` stores a result node and its prefixes.
This bounded change interns exact sequences. It does not implement the complete reference prefix-sharing algorithm.
Existing Rust fixtures cite `LeftRecursion.java`, `Ambiguous1.java`, and `CycleEpsilon.java` in the pinned parser tests.
No new language behavior or grammar support is claimed.

## Executed checks

The first checks used an isolated crate because concurrent runtime changes could prevent the main crate from compiling.
The crate copied `grammar`, `restrictions`, `forest`, `source`, `parser`, and `grammar_module` without changes.
Its library root re-exported their existing types. It omitted the evaluator and the command parser.
The baseline used the original parser file. The candidate used the stable parser file identified below.

| Check | Result |
| --- | --- |
| Isolated baseline, `cargo test --release` | 54 passed |
| Isolated candidate, `cargo test` | 54 passed |
| Isolated candidate, `cargo test --release` | 54 passed |
| Main crate, selected release tests and parser example | 56 passed |
| Generated baseline/candidate comparison | 3,100 matching observations |
| Isolated candidate Wasm parser probe in Node | 25 checks passed |
| `rustfmt --check src/parser.rs` | Passed |

The main-crate command was:

```sh
cargo test --release --test parser --test restrictions --test grammar_module --test grammar_interruption --example parser_probe
```

The four integration suites contain 16 parser, 18 restriction, 14 grammar-module, and six interruption tests.
The parser example adds two Rust tests.
They cover ordered children, ambiguity, nullable and unit cycles, late edges, priorities, lexical conditions,
restriction contexts, Unicode error locations, incomplete input, interruption, and restart.

The generated comparison used 100 deterministic grammars with three nonterminals.
Each nonterminal had an empty rule, an atom rule, and three generated rules of zero to three symbols.
Each grammar parsed all 31 binary strings of lengths zero through four.
The comparison retained all arena nodes, alternative multiplicity, productions, child order, spans, ambiguity, and cycle flags.
It normalized node IDs through symbol, kind, and span. All generated calls used the unrestricted context.
It sorted node and alternative records before comparison. Errors used their complete debug records.
The existing restriction tests separately check contexts that can produce distinct nodes at the same span.

The Wasm check copied `examples/parser_probe.rs` into the isolated crate.
It used the existing smoke assertions, with the expected import list changed to empty for that crate.
The isolated artifact was 361,876 bytes. Node v24.11.1 passed all 25 checks.
These checks do not establish browser behavior or the full runtime Wasm interface.

## Native measurements

Environment: x86_64 Linux, rustc 1.89.0, release profile.
The isolated baseline and candidate used the same remaining source files and measurement code.
The final measurements started after the selected main-crate build completed.
Three process batches alternated baseline/candidate order. Each batch produced five timing samples for each case.
The table reports medians across 15 samples. Each sample divided elapsed time by its parse count.
Long and short cases used ten parses per sample. The ambiguity case used three. Grammar preparation used five.
Grammar construction occurred before timing, except for the grammar-source preparation case.

| Case | Baseline ms | Candidate ms | Change |
| --- | ---: | ---: | ---: |
| One production with 4,096 literal symbols | 52.183 | 1.621 | 96.9% faster |
| Left-recursive sequence with 10,000 characters | 7.266 | 8.228 | 13.2% slower |
| 80 ambiguous expression atoms | 31.027 | 26.231 | 15.5% faster |
| Prepare 200 lexical declarations from source | 42.193 | 33.667 | 20.2% faster |

The complete benchmark process peaked at 70,376 KiB RSS for the baseline and 47,568 KiB for the candidate.
These are medians from three process runs. They include every benchmark case and allocator retention.
They do not measure live per-parse storage.
The short-production regression shows the extra cost of prefix interning when vectors are already short.
No additional representation or special-case path was added for that case.

A continuation now hashes a fixed-size ID instead of its complete prefix.
Extending a prefix uses expected constant time. Completing a production still requires time proportional to its child count.
The long-production case exposes the removed repeated prefix copies. It is not a SpaceTime startup estimate.

## Isolated Wasm measurements

Both versions compiled for `wasm32-unknown-unknown` in release mode.
Node instantiated each version separately. It measured three batches with alternating version order.
Each case had one warm-up call per batch and five measured calls.
The table reports medians across 15 calls. Compilation and instantiation were outside the timers.
Unlike the native parser cases, these exported probes also construct their grammar inside each call.

| Case | Baseline ms | Candidate ms |
| --- | ---: | ---: |
| 4,096 literal symbols | 73.198 | 1.942 |
| 10,000-character left recursion | 8.231 | 8.656 |
| 200 lexical declarations | 43.385 | 40.692 |

Both versions returned 4,097 and 20,001 forest nodes for the long and short cases.
Both grammar-preparation probes returned the expected module-name length of five.
These are isolated Node measurements. The user will run full native and browser/Wasm comparisons.
No new pinned JVM run or complete SpaceTime factory measurement ran in this task.
No end-to-end speedup or first-answer target is claimed from these microbenchmarks.

## Source hashes

All hashes use SHA-256. The baseline parser copy predates this task's parser edits.
The candidate hash identifies the stable file for the coordinating contributor's builds.

| Source | SHA-256 |
| --- | --- |
| Baseline `src/parser.rs` | `0dd771fe73fb2847d8332a060bfe1fb14a3521dc7bb2231efd166ef1c3bf4e4d` |
| Candidate `src/parser.rs` | `67c55a3f3dc760f2d19990c2dbcc47bafb3dccca333fcbeb58044c5718e25b88` |
| Unchanged isolated `src/grammar.rs` | `2a9972f4ca2b4b515f22878b70d1080df132d4e57947f6e2be7b2f2d4ea79ac9` |
| Unchanged isolated `src/restrictions.rs` | `4c206acc2bfc352108b6ac30fbec7a2966cef10e063708da5915e5c40e45e154` |
| Unchanged isolated `src/forest.rs` | `1e1d8e48f7ee47aebd90a593ca09aa5d22129bea01884d330640853f4af55a01` |
| Unchanged isolated `src/source.rs` | `e5c9de600b68ea13da761d68c05325daaab41006a4dc4f9151ca16e9d4cf52d2` |
| Unchanged isolated `src/grammar_module.rs` | `c7be4eff754f29dbc52326fe5ee2c3852a0fab640757e3225934bbb8b8730f03` |
| Temporary `examples/continuation_bench.rs` | `ed04cfb5e66c40055c284da073c9586568d9344b83ee5dfdbfd98eea129f2829` |
| Temporary `examples/compare.rs` | `28998b42b8a727a6c1ba1ee973c86788822888f14b1eb03867da647f766e074a` |
| Temporary `examples/performance_probe.rs` | `d9e1c459e29f847c57e09b7a61b0850f0e31f3e4a467b30bb9b7d375017b0e92` |

## Retained timings

These are the final native sample times in milliseconds per operation.
Each list contains five samples from each of three batches, in batch order.

```json
{
  "before": {
    "long4096": [
      53.182,
      52.183,
      51.541,
      51.101,
      50.671,
      53.912,
      52.792,
      52.477,
      52.356,
      52.329,
      54.132,
      51.188,
      51.515,
      51.443,
      51.269
    ],
    "short10000": [
      7.393,
      7.116,
      7.203,
      7.266,
      7.094,
      7.351,
      7.353,
      7.406,
      7.412,
      7.399,
      7.186,
      7.125,
      7.287,
      7.086,
      7.071
    ],
    "ambiguous80": [
      30.18,
      30.385,
      30.902,
      30.221,
      30.345,
      31.217,
      31.504,
      31.781,
      31.619,
      32.524,
      30.286,
      30.582,
      31.027,
      31.224,
      31.036
    ],
    "grammar200": [
      43.316,
      41.406,
      40.886,
      41.846,
      41.44,
      42.97,
      42.357,
      42.981,
      42.193,
      42.914,
      41.359,
      42.111,
      41.802,
      42.934,
      42.409
    ]
  },
  "after": {
    "long4096": [
      1.897,
      1.571,
      1.621,
      1.61,
      1.573,
      2.051,
      1.506,
      1.554,
      1.631,
      1.629,
      1.795,
      1.589,
      1.644,
      1.683,
      1.591
    ],
    "short10000": [
      8.001,
      7.948,
      7.853,
      7.917,
      7.946,
      8.2,
      8.408,
      8.807,
      8.361,
      8.38,
      8.69,
      8.264,
      8.207,
      8.228,
      8.228
    ],
    "ambiguous80": [
      26.638,
      25.234,
      25.597,
      25.663,
      25.269,
      26.903,
      26.924,
      25.783,
      26.295,
      25.838,
      26.868,
      25.877,
      26.318,
      26.231,
      26.396
    ],
    "grammar200": [
      33.667,
      33.614,
      32.691,
      33.1,
      32.687,
      33.828,
      36.072,
      33.976,
      34.609,
      33.855,
      34.609,
      34.522,
      32.3,
      32.588,
      32.929
    ]
  }
}
```

These are the final isolated Wasm sample times in milliseconds per exported call.
Each list contains five samples from each of three batches, in batch order.

```json
{
  "before": {
    "bench_long": [
      73.847,
      73.838,
      73.076,
      73.836,
      73.177,
      73.131,
      73.035,
      74.413,
      73.416,
      72.979,
      73.295,
      74.24,
      72.491,
      73.165,
      73.198
    ],
    "bench_short": [
      9.343,
      9.213,
      8.701,
      8.272,
      8.092,
      8.168,
      8.166,
      8.284,
      8.283,
      8.214,
      8.324,
      8.224,
      8.204,
      8.136,
      8.231
    ],
    "bench_grammar": [
      53.852,
      46.988,
      43.96,
      43.385,
      43.541,
      42.876,
      42.88,
      42.573,
      42.796,
      42.02,
      42.2,
      49.962,
      43.845,
      44.896,
      42.549
    ]
  },
  "after": {
    "bench_long": [
      2.927,
      2.599,
      2.492,
      2.382,
      2.417,
      1.927,
      1.993,
      1.944,
      1.87,
      1.865,
      1.836,
      1.838,
      1.942,
      1.879,
      1.884
    ],
    "bench_short": [
      9.399,
      9.462,
      9.047,
      8.621,
      8.777,
      8.653,
      8.8,
      8.669,
      8.821,
      8.656,
      8.539,
      8.651,
      8.574,
      8.644,
      8.633
    ],
    "bench_grammar": [
      50.827,
      46.031,
      41.824,
      39.979,
      40.124,
      39.679,
      39.101,
      39.374,
      38.997,
      39.243,
      41.144,
      41.305,
      40.692,
      40.898,
      40.963
    ]
  }
}
```

Native process peak RSS samples, in KiB:

- before: [70492, 70304, 70376].
- after: [47568, 47408, 49164].

## Local reproduction files and limits

The isolated crate remains at `/tmp/parser-continuation-u3lg30hn`.
Its `before/` package contains the baseline parser. Its root package contains the candidate parser.
`examples/continuation_bench.rs` contains the native workloads.
`examples/performance_probe.rs` contains the Wasm workloads.
`examples/compare.rs` contains the generated comparison.
The baseline native executable remains at `/tmp/parser-continuation-bench-before`.
These temporary files are local evidence. They are not tracked project artifacts.

```sh
cargo test --manifest-path /tmp/parser-continuation-u3lg30hn/Cargo.toml --release
cargo run --manifest-path /tmp/parser-continuation-u3lg30hn/Cargo.toml --release --example compare
cargo run --manifest-path /tmp/parser-continuation-u3lg30hn/Cargo.toml --release --example continuation_bench
cargo build --manifest-path /tmp/parser-continuation-u3lg30hn/Cargo.toml --release --example performance_probe --target wasm32-unknown-unknown
cargo build --manifest-path /tmp/parser-continuation-u3lg30hn/before/Cargo.toml --release --example performance_probe --target wasm32-unknown-unknown
```

The isolated build emits dead-code warnings because it omits the runtime consumers of private grammar data.
The supported test cases above passed. This task added no unsupported-case approximation.
The short-production regression remains a measured limit.
Full application, browser, and pinned JVM comparisons remain for integration.
The source cache and runtime value representation remain outside this task's write scope.

## Integrated integer-state hashing

The coordinator added a private word hasher after the integrated profile still assigned about 60% of startup samples to hashing and hash-table work.
This hasher applies only to scheduled items, waiting items, call keys, and prefix-ID pairs.
Those keys contain internal integer IDs and positions.
Each integer mixes into one machine word through rotation, XOR, and wrapping multiplication.
The hash table still uses complete key equality to resolve collisions.
The terminal table retains the standard string-capable hasher.
There is no new dependency or public parser interface.

The baseline/candidate timings above measure prefix interning before this additional change.
The coordinator repeated the generated 3,100-observation forest comparison against the original baseline.
The comparison passed with integer-state hashing.
The full native release suite also passed all 540 tests.
See `experiments/runtime-performance/d23/integer-hash-forest-comparison.log` for the executed comparison.
Full application measurements are recorded in the D23 performance result.
