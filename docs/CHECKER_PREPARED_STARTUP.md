# Prepare checker modules before startup

This native experiment measures how much startup time we can remove by
parsing the bundled checker and its dependencies ahead of time. It uses the
same checker sources that the browser SDK packages.
[Decision D38](DECISIONS.md#d38-build-time-checker-parsing-experiment)

## Results

The probe used three fresh processes per path on logical CPU 0. It used
the same release build for both paths and alternated their order.
The values below are medians.

| Measurement | Source | Prepared |
| --- | ---: | ---: |
| Time until the checker is ready | 24.42 s | 8.57 s |
| Peak startup RSS | 1,054 MiB | 836 MiB |
| Decode the prepared artifact | — | 81 ms |
| First saved-module check after startup | 1.91 s | 1.76 s |

All 80 module lookups used prepared declarations in each prepared run.
Both paths returned the expected diagnostics and source ranges. Startup
took 65% less time and used 218 MiB less peak resident memory. The three
source runs took 22.96–24.45 s. The prepared runs took 8.26–8.59 s.

The prototype adds a 1.72 MiB compressed artifact to the source workspace.
The workspace alone is 241 KiB when compressed with gzip. The additional
download and Wasm memory use still need browser measurements. The prototype
keeps a copy of the exact source with each prepared module.

[Raw measurements and artifact hashes](../experiments/checker-feasibility/checker-prepared-startup.json)

## Product results (D58)

Measured on 2026-12-23 with the current pin. The SDK now ships
`checker/modules.prepared` (1.45 MiB). Wasm runs under Node 24. Each row is
one run on one machine. The checker output was identical in all runs.

| Wasm under Node | Source | Prepared |
| --- | ---: | ---: |
| Load the artifact | — | 0.15 s |
| Checker ready | 17.6 s | 1.2 s |

| Chromium, save to result | Source, before | Source, after | Prepared, after |
| --- | ---: | ---: | ---: |
| First save, small module | 20.9 s | 20.0 s | **2.6 s** |
| Later save, small module | 0.44 s | 0.36 s | 0.32 s |
| Module with 10 functions | 37.8 s | 9.9 s | **9.7 s** |

"Before" and "after" refer to these interpreter changes:

1. The concrete pattern cache holds 4,096 patterns, not 256. The checker has
   more than 256 pattern sites. A 5-function module prepared 275 sites 1,537
   times, which took 9.8 s of 10.8 s in native Rust.
2. The closure of priority and associativity relations searches successors.
   It no longer compares every pair with every pair.
3. The session keeps imported function lookups from module scopes. A change
   to a module scope or a scope collection clears them.

The 10-function module took 36.2 s before, 12.9 s after changes 1 and 2, and
9.8 s after change 3 (Wasm under Node).

Run [the Wasm probe](../experiments/checker-feasibility/prepared_wasm.cjs) or
[the browser probe](../experiments/checker-feasibility/prepared_browser.cjs).

### Open cost

Large modules are still slow. The next table compares the pinned JVM with
native Rust after all changes. Each module repeats one function with a loop,
a match, a switch, and a call. The JVM ran the same adapter in one process.
Its values are the second run of each size. All runs reported no errors.

| Functions | JVM | Native Rust | Native peak memory |
| ---: | ---: | ---: | ---: |
| 10 | 0.8 s | 9.7 s | 1.3 GiB |
| 20 | 1.3 s | 23.5 s | 2.0 GiB |
| 50 | 3.3 s | 124 s | 5.0 GiB |

The checker grows linearly on the JVM. The interpreter does not. The
50-function case needs more memory than 32-bit Wasm can address. It was not
run in a browser. A profile of the 20-function case shows value copies,
allocation and release, and linear map lookups with source location keys.
It does not establish the share of each cause in the growth.

This result does not support a checker in Rust now.

### Element assignment in place (D59)

Temporary counters showed that map assignment copied the whole map. In the
50-function case, this was about 400 million entries. D59 removes the copy and
the full declared type check. The times are for one check.

| Functions | Native before | Native after | Wasm before | Wasm after |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 10.3 s | 7.5 s | 11.0 s | 8.4 s |
| 20 | 24.7 s | 14.2 s | 24.7 s | 15.2 s |
| 50 | 130 s | 45 s | not run | not run |

Wasm ran in Node, not in a browser. Peak memory did not change. The checker
reports were identical for the three sizes (native and Wasm) and for two
modules with type errors (native).

In a prototype, linear searches in maps and sets took at most 16% of the
remaining time. Indexed maps and sets need a new decision.

### Checker coverage

`util::Reflective::getFingerprint` now exists, so functions with pattern
parameters check. Six such modules gave the same diagnostics, types, and
definitions as the pinned JVM checker. A location literal as a parameter still
stops the checker.

The checker accepts modules with `lexical` and `syntax` declarations. Four
differences from the pinned interpreter caused the earlier stop:

- An extended module replaced functions with a constructor of the same name.
  The interpreter now keeps both, as the pinned interpreter does.
- `Content::head` and `Content::delete`, which `extend Content` exports again,
  hid the `List` functions of the same name.
- A constructor pattern did not match a parse tree. It now matches the
  production label and the arguments without layout and literals.
- A tree from a binary file had no `src` field when the reading module did not
  import `ParseTree`.

Thirteen modules gave the same diagnostics and definitions as the pinned JVM
checker. The types also agree, except for the order of syntax alternatives and
conditions in two type strings. One message lists the same words in a
different order.

A module that imports `ParseTree` or `String` also works now:

- The packaging step replaces the build machine paths in the library models
  (D61).
- The parser builds all list rules as left-recursive rules (D62). Before, the
  memory for one token or list grew with the square of its length. A parse of
  `IO.rsc` needed more than 4 GB and now needs 340 MB. A list of 4,000
  comma-separated items needed 3.5 GB and now needs 92 MB.
- The limit for one parse tree is 1,000,000 nodes, not 100,000.

Four modules that import library modules gave the same diagnostics and
definitions as the pinned JVM checker. In Wasm, three such modules used 675 to
812 MiB.

## Remaining startup work

A separate Samply recording used the prepared path at 199 Hz. Of 1,557
startup samples, 1,480 included `declarations_with_contexts` and 1,457
included its grammar source reader. These groups overlap. One sample
included the ordinary module parser. The sample covers native startup and
uses an estimated ready boundary.

The module loader combines the grammar declarations visible from each scope
and parses that combined source to build its grammar definitions. The
follow-up experiment counts those inputs and tests reuse during a single
module-group load. It compares the ordered declaration text, defining
module names, and dependency lists. It shares successful definitions for
matching inputs. Each group load starts with a new cache.
[Module grammar loading](../src/session/modules.rs#L1136)

The edit test loads two modules that import the same grammar and parse
through it. A reload changes the accepted literal for both modules, and
the old input produces a parse error. A second edit with an invalid
declaration reports the error on the dependency source. These checks
pass with reuse enabled and disabled.

### Grammar reuse results

The checker requested grammar definitions for 41 modules. All 41 had the
same ordered input from `lang::rascal::syntax::Rascal`. That input contained
136 declarations and 30,721 bytes of declaration text. The trial built
the definitions once and reused them 40 times.

| Native path | Checker ready | Build grammar definitions | Peak startup RSS |
| --- | ---: | ---: | ---: |
| Source modules | 29.62 s | 9.71 s | 1,058 MiB |
| Source modules with grammar reuse | 19.75 s | 0.24 s | 1,056 MiB |
| Prepared module declarations | 9.50 s | 8.70 s | 832 MiB |
| Prepared declarations with grammar reuse | 1.07 s | 0.25 s | 600 MiB |

The probe used a separate native release process for each run on logical
CPU 0. Each row is the median of two runs. The second round reversed the
order. All four paths returned the same diagnostic and source range for
the invalid module. The valid module passed in each run. The first
saved-module check after startup took 1.73 s with both optimizations.

Grammar reuse works with source modules and requires no new SDK payload.
With both optimizations in place, preparing the remaining grammar
definitions at build time would target about 0.25 s of measured work.
These measurements cover native Rust.

[Measurements and input groups](../experiments/checker-feasibility/checker-grammar-reuse.json)

### Module-loader implementation

The module loader now shares successful grammar definitions within one module
group. It creates a new cache for a reload. A function retained from the old
group still uses that group's grammar. Diagnostics from invalid grammar
declarations still point to the dependency source.

The loader uses the ordered declaration text, defining module names, and
dependency lists as its key. It checks for interruption before it uses a
cached definition. The SDK continues to supply sources.

One paired Wasm run under Node 24 used logical CPU 0 and the same source
workspace for both builds. Startup fell from 26.63 s with the v0.1.4 SDK
binary to 18.12 s with the new loader. The first check took 3.03 s and
3.02 s, respectively. Both runs returned the same argument type
diagnostic at offset 62 with length 4. Both passed the imported grammar
edit and retained-function checks. Wasm linear memory at startup was
769 MiB in both runs.

## What the probe measures

- A recording process starts the checker from source. It saves the parsed
  declarations and their exact source text in a gzip-compressed JSON file.
- Each source run starts a fresh native interpreter, reads the workspace,
  and loads the checker from source.
- Each prepared run starts a fresh native interpreter, reads the same
  workspace, and decodes the prepared declarations. It uses a prepared module
  only when the source URI and text match. Both paths still build the module
  scopes and run the Rascal initializers.
- After startup, the probe checks two small saved modules that import `Map`.
  The first calls `domain` and must pass. The second returns a string where the
  declaration requires an integer. The probe checks the message, source path,
  offset, and length.

Startup ends when the interpreter returns `true` after loading the active
checker module. The timer includes session creation, local workspace reads,
and artifact decoding. Linux reports peak process resident memory up to that
point. The first saved-module check has its own timer.

## Reproduce

Use Linux and the pinned Rascal and TypePal sources from the checker
experiment. Apply the probe to a detached checkout. Use a CPU number from
the process affinity mask. The commands assume that the pinned Rascal
checkout is present in `references/rascal`.

```sh
probe_dir=$(mktemp -d)
git worktree add --detach "$probe_dir/runtime" 03ae85ac
ln -s "$PWD/references" "$probe_dir/runtime/references"
git -C "$probe_dir/runtime" apply --unidiff-zero \
  "$PWD/experiments/checker-feasibility/prepared-startup.patch"
(
  cd "$probe_dir/runtime"
  RASCAL_PROBE_REVISION=$(git rev-parse HEAD) \
    cargo build --locked --release --features checker-startup-probe \
    --example checker_prepared_startup
)
python3 experiments/checker-feasibility/prepared_startup.py \
  "$probe_dir/runtime" "$probe_dir/run" --cpu 0
```

The probe and its format belong to this experiment. The SDK and browser
worker still load their checker modules from source.
[Checker setup](../experiments/checker-feasibility/README.md)

### Grammar reuse

Use the same setup with checkout `001be03`. After you apply the first patch,
apply the grammar reuse patch. Build the same release probe with the checkout
revision in `RASCAL_PROBE_REVISION`.

```sh
git -C "$probe_dir/runtime" apply --unidiff-zero \
  "$PWD/experiments/checker-feasibility/grammar-reuse.patch"
(
  cd "$probe_dir/runtime"
  RASCAL_PROBE_REVISION=$(git rev-parse HEAD) \
    cargo build --locked --release --features checker-startup-probe \
    --example checker_prepared_startup
)
python3 experiments/checker-feasibility/prepared_startup.py \
  "$probe_dir/runtime" "$probe_dir/run" --cpu 0 --pairs 2 --grammar-reuse
for mode in observe reuse; do
  RASCAL_GRAMMAR_STUDY=$mode cargo test --locked --release \
    --manifest-path "$probe_dir/runtime/Cargo.toml" \
    --features checker-startup-probe --test grammar_reuse_probe -- --nocapture
done
```
