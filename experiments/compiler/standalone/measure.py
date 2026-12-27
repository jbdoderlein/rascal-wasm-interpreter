"""Build and measure standalone programs. See README.md.

Usage: measure.py PROGRAMS OUTPUT
PROGRAMS has one directory from compile_program for each program.
"""
import gzip, json, os, pathlib, shutil, subprocess, sys

programs, output = map(pathlib.Path, sys.argv[1:])
root = pathlib.Path(__file__).resolve().parents[3]
output.mkdir(parents=True, exist_ok=True)
TARGETS = {"native": "x86_64-unknown-linux-gnu", "wasm": "wasm32-unknown-unknown"}
# scripts/compile-standalone.sh uses the first profile.
default = {"STRIP": "symbols", "LTO": "fat", "CODEGEN_UNITS": "1", "PANIC": "abort"}
variants = {
    "O3": default | {"OPT_LEVEL": "3"},
    "s": default | {"OPT_LEVEL": "s"},
    "z": default | {"OPT_LEVEL": "z"},
}


def build(target, variant):
    built = {}
    for program in sorted(programs.iterdir()):
        suffix = ".wasm" if target == "wasm" else ""
        built[program.name] = output / f"{target}-{variant}-{program.name}{suffix}"
        # One path for all programs keeps the dependencies.
        inputs = output / "inputs" / f"{target}-{variant}"
        inputs.mkdir(parents=True, exist_ok=True)
        for file in program.iterdir():
            shutil.copyfile(file, inputs / file.name)
        env = os.environ | {f"CARGO_PROFILE_RELEASE_{k}": v for k, v in variants[variant].items()}
        env |= {"RUSTFLAGS": "-Adead_code", "RASCAL_STANDALONE": str(inputs)}
        env["RASCAL_COMPILED"] = str(inputs / "compiled.rs")
        env["RASCAL_LIBRARY"] = str(inputs / "library.txt")
        directory = output / "target" / f"{target}-{variant}"
        subprocess.run(
            ["cargo", "build", "-q", "--locked", "--release", "--manifest-path", root / "Cargo.toml",
             "--target-dir", directory, "--target", TARGETS[target],
             "--features", "standalone", "--example", "standalone"],
            env=env, check=True, stdin=subprocess.DEVNULL,
        )
        path = directory / TARGETS[target] / f"release/examples/standalone{suffix}"
        shutil.copy(path, built[program.name])
    return target, variant, built


def sizes(target, variant, program, path):
    data = path.read_bytes()
    sizes = {"bytes": len(data), "gzip": len(gzip.compress(data, 9))}
    return {"target": target, "variant": variant, "program": program} | sizes


jobs = [(target, variant) for variant in variants for target in TARGETS]
results = [build(*job) for job in jobs]  # One build at a time limits the memory.
records = [sizes(t, v, p, path) for t, v, built in results for p, path in built.items()]
for r in records:
    print(f"| {r['target']} | {r['variant']} | {r['program']} "
          f"| {r['bytes'] / 1e6:.2f} | {r['gzip'] / 1e6:.2f} |")
(output / "results.json").write_text(json.dumps(records, indent=1))
