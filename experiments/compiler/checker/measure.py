"""Measure the variants of the checker. See README.md.

Usage: measure.py PREPARED INTERPRETER.wasm
PREPARED is the output of prepare.py. It also contains the files `native-O3`, `native-Os`,
`wasm-O3.wasm`, `wasm-Os.wasm`, `linked.wasm`, and the probe `linked-native`.
The variants run in turn, each time in a new process. Each number is the best of ROUNDS rounds.
A session checks one module six times. Each check has a different comment at its end.
"""
import gzip
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time

ROUNDS = 7
here = pathlib.Path(__file__).resolve().parent
root = here.parents[2]
prepared, interpreter = (pathlib.Path(p).resolve() for p in sys.argv[1:])
models = prepared / "native/models"
MODULES = {"small": None, "Rich": root / "experiments/compiler/inputs/Rich.rsc",
           "Graph": root / "stdlib/analysis/graphs/Graph.rsc"}
probe = root / "target/release/examples/compiler_probe"
VARIANTS = {
    "native interpreter": (probe, [probe, prepared / "native"]),
    "native linked": (prepared / "linked-native", [prepared / "linked-native", prepared / "native"]),
    "native -Os": (prepared / "native-Os", [prepared / "native-Os"]),
    "native -O3": (prepared / "native-O3", [prepared / "native-O3"]),
}
for name, file in (("interpreter", interpreter), ("linked", prepared / "linked.wasm"),
                   ("-Os", prepared / "wasm-Os.wasm"), ("-O3", prepared / "wasm-O3.wasm")):
    VARIANTS[f"wasm {name}"] = (file, ["node", here / "wasm.mjs", prepared / "wasm", file])


def cases(directory, name, path):
    text = path.read_text() if path else "module Small\n\nint increment(int n) = n + 1;\nstr s = 1;\n"
    entry = re.search(r"^module (\S+)", text, re.M)[1]
    for at in range(6):
        file = pathlib.Path(directory) / f"{name}{at}.json"
        file.write_text(json.dumps([entry, {entry: f"{text}// {at}\n"}]))
        yield str(file)


def run(command, arguments):
    """The output, the error text, the time in ms, and the memory in MB."""
    start = time.perf_counter()
    process = subprocess.Popen([*map(str, command), *arguments], cwd=models, text=True,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    output, errors = process.stdout.read(), process.stderr.read()
    _, status, usage = os.wait4(process.pid, 0)
    assert status == 0, errors
    return output, errors, (time.perf_counter() - start) * 1e3, usage.ru_maxrss / 1e3


best = {name: {} for name in VARIANTS}
with tempfile.TemporaryDirectory() as directory:
    files = {name: list(cases(directory, name, path)) for name, path in MODULES.items()}
    for _ in range(ROUNDS):
        for variant, (_, command) in VARIANTS.items():
            row = best[variant]

            def keep(key, value):
                row[key] = min(row.get(key, value), value)
            wasm = command[0] == "node"
            _, errors, total, _ = run(command, [] if wasm else ["--time"])
            for key in ("compile", "start") if wasm else ():
                keep(key, float(re.search(rf"^{key}: ([\d.]+)", errors, re.M)[1]))
            if not wasm:
                keep("start", total)
            for name, paths in files.items():
                output, errors, _, memory = run(command, paths if wasm else ["--time", *paths])
                times = [int(n) / 1e6 for n in re.findall(r"^nanoseconds: (\d+)", output, re.M)]
                keep(f"{name} 1", times[0])
                keep(f"{name} n", min(times[1:]))
                if wasm:
                    memory = float(re.search(r"^memory: ([\d.]+)", errors, re.M)[1])
                keep(f"{name} MB", memory)
columns = ["compile", "start", *(f"{name} {part}" for name in MODULES for part in ("1", "n", "MB"))]
print("| Variant | MB | gzip |", " | ".join(columns), "|")
print("| --- |" + " ---: |" * (len(columns) + 2))
for variant, (file, _) in VARIANTS.items():
    data = file.read_bytes()
    sizes = [f"{len(data) / 1e6:.1f}", f"{len(gzip.compress(data, 9)) / 1e6:.1f}"]
    values = [f"{best[variant][c]:.0f}" if c in best[variant] else "" for c in columns]
    print("|", " | ".join([variant, *sizes, *values]), "|")
