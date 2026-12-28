"""Compare standalone programs with `rascal`. See README.md.

Usage: check.py RASCAL COMPILE_PROGRAM PATTERN...
A pattern is the path of an executable or a Wasm file, with {} for the program name.
COMPILE_PROGRAM must reject the modules in `inputs/rejected`: one error or more for each
line that ends with `// error`, and no error for another line.
"""
import pathlib, re, subprocess, sys, tempfile

here = pathlib.Path(__file__).parent
inputs = here / "inputs"
rascal, compiler, *patterns = sys.argv[1:]
CASES = [
    ("Hello", []),
    ("Hello", ["unexpected"]),
    ("Kernels", []),
    ("Calculator", []),
    ("Calculator", ["a*(b+2)", "", 'quote " < > \\ \' é \t end', "12"]),
    ("Failure", []),
    ("Failure", ["x"]),
    ("Overloads", []),
    ("Shapes", []),
    ("Variables", []),
    ("Language", []),
    ("Position", []),
    ("Closures", []),
    ("Contents", []),
    ("Targets", []),
    ("Leaves", []),
    ("Extension", []),
]


def run(command):
    result = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, cwd=inputs)
    return result.returncode, result.stdout, result.stderr


failed = 0
for module in sorted((inputs / "rejected").glob("*.rsc")):
    with tempfile.TemporaryDirectory() as output:
        result = run([compiler, output, module, module.parent])
        written = list(pathlib.Path(output).iterdir())
    lines = module.read_text().splitlines()
    expected = {at for at, line in enumerate(lines, 1) if line.endswith("// error")}
    actual = {int(at) for at in re.findall(rf"{module.name}:(\d+):\d+$", result[2].decode(), re.M)}
    ok = result[0] == 1 and expected == actual and not written
    failed += not ok
    print("pass" if ok else "FAIL", "rejected", module.name)
    if not ok:
        print(result[2].decode())
for pattern in patterns:
    for name, arguments in CASES:
        path = pattern.replace("{}", name)
        wasm = path.endswith(".wasm")
        if wasm and (arguments or name in ("Failure", "Position", "Extension")):
            continue  # The Wasm program has no arguments.
        if not pathlib.Path(path).exists():
            failed += 1
            print("FAIL", path, "is missing")
            continue
        expected = run([rascal, inputs / f"{name}.rsc", *arguments])
        if name in ("Overloads", "Variables", "Extension"):
            expected = run([rascal, "run", "--module", name, "--source", inputs])
        actual = run(["node", here / "run-wasm.mjs", path] if wasm else [path, *arguments])
        ok = expected == actual
        failed += not ok
        print("pass" if ok else "FAIL", path, arguments, "exit status", actual[0])
        if not ok:
            print("  expected", expected, "\n  actual  ", actual)
sys.exit(failed > 0)
