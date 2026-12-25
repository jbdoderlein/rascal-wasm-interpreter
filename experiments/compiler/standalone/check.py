"""Compare standalone programs with `rascal`. See README.md.

Usage: check.py RASCAL PATTERN...
A pattern is the path of an executable or a Wasm file, with {} for the program name.
"""
import pathlib, subprocess, sys

here = pathlib.Path(__file__).parent
inputs = here / "inputs"
rascal, *patterns = sys.argv[1:]
CASES = [
    ("Hello", []),
    ("Hello", ["unexpected"]),
    ("Kernels", []),
    ("Calculator", []),
    ("Calculator", ["a*(b+2)", "", 'quote " < > \\ \' é \t end', "12"]),
    ("Failure", []),
    ("Failure", ["x"]),
    ("Overloads", []),
]


def run(command):
    result = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, cwd=inputs)
    return result.returncode, result.stdout, result.stderr


failed = 0
for pattern in patterns:
    for name, arguments in CASES:
        path = pattern.replace("{}", name)
        wasm = path.endswith(".wasm")
        if wasm and (arguments or name == "Failure"):
            continue  # The Wasm program has no arguments.
        expected = run([rascal, inputs / f"{name}.rsc", *arguments])
        if name == "Overloads":
            expected = run([rascal, "run", "--module", name, "--source", inputs])
        actual = run(["node", here / "run-wasm.mjs", path] if wasm else [path, *arguments])
        ok = expected == actual
        failed += not ok
        print("pass" if ok else "FAIL", path, arguments, "exit status", actual[0])
        if not ok:
            print("  expected", expected, "\n  actual  ", actual)
sys.exit(failed > 0)
