# Native profiling tools

See [the findings](../../../docs/PROFILING_TOOLS.md).
The tools use a separate optimized native build with line information and frame pointers.
The production runtime sources and Wasm artifact retain the verified D23 hashes.

Run from the repository root:

```sh
python3 experiments/runtime-performance/tools/run.py --tool samply
python3 experiments/runtime-performance/tools/analyze-samply.py
python3 experiments/runtime-performance/tools/run.py --tool callgrind
python3 experiments/runtime-performance/tools/run.py --tool massif
python3 experiments/runtime-performance/tools/summarize.py
```

The driver uses the prepared native SpaceTime workspace and the seven selected event requests.
Samply records on one permitted CPU to keep its buffers within this machine's locked-memory limit.
Callgrind collection starts immediately before the first answer and stops after it returns.
Massif measures startup and the full selected sequence.
The driver records monotonic timestamps for precise phase selection.
Per-tool environment records contain build hashes, commands, and tool versions.

Open the sampled profile with:

```sh
samply load experiments/runtime-performance/tools/native-phases.json.gz
```

`native/Cargo.toml` is an independent profiling crate. It has no production API.
It requires Valgrind headers, a C compiler, and `ar`.
Its client requests are no-ops outside Callgrind.
The raw profile files and build output are local generated data.
Summary files record the findings. Profiler elapsed times are not benchmark results.
