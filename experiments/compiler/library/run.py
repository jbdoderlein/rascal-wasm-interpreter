#!/usr/bin/env python3
"""Test executables that contain only some library functions (`RASCAL_LIBRARY`).

The modules in `differential/agree` run with the functions that `library_functions` selects
for them. The results must be the same as with all functions. A command can also use a
function that is not in its module. It must then give the error `NotLinked`.

`Selected.rsc` runs with the functions in `selected.txt`. `expected.json` contains its results.
"""
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "differential"))
from run import TARGET, cargo, run  # noqa: E402


def build(name, path):
    binary = cargo("differential_probe", TARGET / name, RASCAL_LIBRARY=str(path))
    count = len(path.read_text().split())
    print(f"{name}: {count} functions, {binary.stat().st_size} bytes")
    return binary


def not_linked(record, functions):
    """The error names a function that the build did not select."""
    diagnostic = (record["result"] or {}).get("diagnostic") or {}
    name = diagnostic.get("message", "").split(" ")[-1].rstrip(".")
    return diagnostic.get("kind") == "NotLinked" and name not in functions


def main():
    modules = sorted((HERE.parent / "differential/agree").glob("*.rsc"))
    complete = cargo("differential_probe", TARGET)
    print(f"complete: {complete.stat().st_size} bytes")
    command = [cargo("library_functions", TARGET), *modules]
    functions = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    path = TARGET / "library-agree.txt"
    path.write_text(functions)
    selected = build("library-agree", path)
    commands = errors = failures = 0
    for module in modules:
        left, right = run(complete, module), run(selected, module)
        commands += len(left)
        failures += len(left) != len(right)
        for a, b in zip(left, right):
            if a != b and not_linked(b, functions.split()):
                errors += 1
            elif a != b:
                failures += 1
                print(f"{module.name}: {a['command']}\n  {a['result']}\n  {b['result']}")
    print(f"{commands} commands, {errors} NotLinked, {failures} differences")

    module = HERE / "Selected.rsc"
    small = build("library-small", HERE / "selected.txt")
    actual = {}
    for record in run(small, module):
        result = record["result"]
        error = result["diagnostic"]
        actual[record["command"]] = (
            f"{error['kind']}: {error['message']}" if error else result["output"] + str(result["value"])
        )
    expected = json.loads((HERE / "expected.json").read_text())
    if actual != expected:
        failures += 1
        print(json.dumps(actual, indent=2))
    sys.exit(failures > 0)


if __name__ == "__main__":
    main()
