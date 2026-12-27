"""Compare the times of `rascal` and of the executables of measure.py. See README.md.

Usage: times.py RASCAL OUTPUT PROGRAM...
The variants run in turn, because other programs can use the machine.
"""
import json, pathlib, subprocess, sys, time

rascal, output, *programs = sys.argv[1:]
output, here = pathlib.Path(output), pathlib.Path(__file__).resolve().parent
for program in programs:
    commands = {
        "rascal": [rascal, here / f"inputs/{program}.rsc"],
        "native O3": [output / f"native-O3-{program}"],
        "native s": [output / f"native-s-{program}"],
        "native z": [output / f"native-z-{program}"],
    }
    best = dict.fromkeys(commands, float("inf"))
    for _ in range(20):
        for name, command in commands.items():
            start = time.perf_counter()
            subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True)
            best[name] = min(best[name], (time.perf_counter() - start) * 1000)
    for variant in ("O3", "s", "z"):
        path = output / f"wasm-{variant}-{program}.wasm"
        result = json.loads(subprocess.check_output(["node", here / "run-wasm.mjs", path, "20"]))
        best[f"wasm {variant}"] = result["run"]
        best[f"wasm {variant}, compilation"] = result["compile"]
    print(program, ", ".join(f"{name}: {ms:.1f} ms" for name, ms in best.items()), flush=True)
