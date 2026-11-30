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

## Remaining startup work

A separate Samply recording used the prepared path at 199 Hz. Of 1,557
startup samples, 1,480 included `declarations_with_contexts` and 1,457
included its grammar source reader. These groups overlap. One sample
included the ordinary module parser. The sample covers native startup and
uses an estimated ready boundary.

The module loader still combines the grammar declarations visible from
each scope and parses that combined source to build its grammar
definitions. That is the next place to measure. Count repeated grammar
inputs, then test whether fixed inputs can share definitions or be prepared
at build time. Check that changing an imported grammar still changes the
definitions for its users.
[Module grammar loading](../src/session/modules.rs#L1136)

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
