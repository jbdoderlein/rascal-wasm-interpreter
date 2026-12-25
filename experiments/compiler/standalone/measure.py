"""Build and measure variants of standalone programs. See README.md.

Usage: measure.py ROOT PROGRAMS OUTPUT [VARIANT_ROOT NAME]...
ROOT is the repository. PROGRAMS has one directory from compile_program for each program.
A VARIANT_ROOT is a copy of the repository with a patch.
"""
import concurrent.futures, gzip, json, os, pathlib, shutil, subprocess, sys, time

root, programs, output, *patched = sys.argv[1:]
root, programs, output = map(pathlib.Path, (root, programs, output))
output.mkdir(parents=True, exist_ok=True)
TARGETS = {"native": "x86_64-unknown-linux-gnu", "wasm": "wasm32-unknown-unknown"}
strip = {"STRIP": "symbols"}
lto = strip | {"LTO": "fat", "CODEGEN_UNITS": "1"}
abort = lto | {"PANIC": "abort"}
small = abort | {"OPT_LEVEL": "z"}
# Each variant has a source tree, the library texts, and the profile.
variants = {
    "complete library": (root, "all", {}),
    "needed texts": (root, "", {}),
    "strip": (root, "", strip),
    "LTO": (root, "", lto),
    "panic=abort": (root, "", abort),
    "opt-level=s": (root, "", abort | {"OPT_LEVEL": "s"}),
    "opt-level=z": (root, "", small),
}
for tree, name in zip(patched[::2], patched[1::2]):
    variants[name] = (pathlib.Path(tree), "", abort)
    variants[name + ", z"] = (pathlib.Path(tree), "", small)
FINAL = [name for name in variants if name not in list(variants)[:4] + ["opt-level=s"]]
library = "\n".join(
    "::".join(p.relative_to(root / "stdlib").with_suffix("").parts)
    for p in sorted((root / "stdlib").rglob("*.rsc"))
)


def build(target, variant):
    tree, texts, profile = variants[variant]
    slug = f"{target}-{''.join(c if c.isalnum() else '_' for c in variant)}"
    built = {}
    for program in sorted(programs.iterdir()):
        if program.name != "Hello" and variant not in FINAL:
            continue
        suffix = ".wasm" if target == "wasm" else ""
        built[program.name] = output / f"{slug}-{program.name}{suffix}"
        if built[program.name].exists():
            continue
        # One path for all programs keeps the dependencies.
        inputs = output / "inputs" / slug
        inputs.mkdir(parents=True, exist_ok=True)
        for file in program.iterdir():
            text = library.encode() if texts and file.name == "library.txt" else file.read_bytes()
            (inputs / file.name).write_bytes(text)
        env = os.environ | {f"CARGO_PROFILE_RELEASE_{k}": v for k, v in profile.items()}
        env |= {"RUSTFLAGS": "-Awarnings", "RASCAL_STANDALONE": str(inputs)}
        env["RASCAL_COMPILED"] = str(inputs / "compiled.rs")
        start = time.time()
        subprocess.run(
            ["cargo", "build", "-q", "--locked", "--release", "--manifest-path", tree / "Cargo.toml"]
            + ["--target-dir", output / "target" / slug, "--target", TARGETS[target]]
            + ["--features", "standalone", "--example", "standalone"],
            env=env, check=True, stdin=subprocess.DEVNULL,
        )
        path = output / "target" / slug / TARGETS[target] / f"release/examples/standalone{suffix}"
        shutil.copy(path, built[program.name])
        print(f"{target:6} {variant:28} {program.name:10} built in {time.time() - start:.0f} s", flush=True)
    return target, variant, built


def native_time(command):
    best = float("inf")
    for _ in range(20):
        start = time.perf_counter()
        subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True)
        best = min(best, time.perf_counter() - start)
    return {"run": best * 1000}


def record(target, variant, program, path, times):
    data = path.read_bytes()
    sizes = {"bytes": len(data), "gzip": len(gzip.compress(data, 9))}
    return {"target": target, "variant": variant, "program": program} | sizes | times


jobs = [(target, variant) for variant in variants for target in TARGETS]
with concurrent.futures.ThreadPoolExecutor(6) as pool:
    results = list(pool.map(lambda job: build(*job), jobs))
records = []
for target, variant, built in results:
    for program, path in built.items():
        if target == "native":
            times = native_time([path])
        else:
            times = json.loads(subprocess.check_output(
                ["node", pathlib.Path(__file__).with_name("run-wasm.mjs"), path, "10"]))
        records.append(record(target, variant, program, path, times))
for r in records:
    print(f"| {r['target']} | {r['variant']} | {r['program']} | {r['bytes'] / 1e6:.2f} | {r['gzip'] / 1e6:.2f} "
          f"| {r.get('compile', 0):.1f} | {r['run']:.1f} |")
(output / "results.json").write_text(json.dumps(records, indent=1))
