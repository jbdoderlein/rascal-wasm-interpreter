#!/usr/bin/env python3
"""Compare the interpreter with compiled code.

Use: run.py [DIRECTORY...]

Each module gives its commands in lines that start with `// > `. The commands of one
module share one session. The line `// edit NAME` changes the text of the module NAME,
so the evaluator interprets it. The comparison includes the value, the output, and the
kind, message, and location of an error.

The modules in `agree` must give the same results with both binaries.

The position of a `ResourceLimit` or `Interrupted` error can differ, because compiled code
uses less stack and fewer steps. The modules do not compare such a position.

`target/differential.txt` tells which functions the compiler translates.
"""
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TARGET = ROOT / "target"
CODE = TARGET / "differential.rs"
# One operation on a very large number can take hours.
SECONDS = 300


def cargo(example, target, **variables):
    command = ["cargo", "build", "--locked", "--release", "--example", example]
    command += ["--manifest-path", str(ROOT / "Cargo.toml")]
    environment = {k: v for k, v in os.environ.items() if k != "RASCAL_COMPILED"}
    environment |= {"CARGO_TARGET_DIR": str(target), **variables}
    subprocess.run(command, env=environment, check=True, stdin=subprocess.DEVNULL)
    return target / "release/examples" / example


def run(binary, module):
    """The records of a module, or the records before the time limit and None."""
    try:
        result = subprocess.run(
            [binary, module], capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=SECONDS
        )
    except subprocess.TimeoutExpired as error:
        lines = (error.stdout or b"").decode().split("\n")[:-1]
        return [json.loads(line) for line in lines] + [None]
    records = [json.loads(line) for line in result.stdout.splitlines()]
    if result.returncode:
        records.append({"command": "exit", "result": result.stderr.strip()[-600:]})
    return records


def differs(left, right):
    """Compiled code needs fewer steps, so the step limit stops the interpreter first."""
    result = left["result"]
    stopped = isinstance(result, dict) and (result["diagnostic"] or {}).get("kind") == "Interrupted"
    return left != right and not stopped


def main():
    groups = [Path(p).resolve() for p in sys.argv[1:]] or [HERE / "agree"]
    modules = [path for group in groups for path in sorted(group.glob("*.rsc"))]
    compiler = cargo("compile_modules", TARGET)
    report = subprocess.run(
        [compiler, CODE, *modules],
        env=os.environ | {"VERBOSE": "1"},
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    (TARGET / "differential.txt").write_text(report)
    print("\n".join(l for l in report.splitlines() if not l.startswith("{")))
    if "rejected: " in report:
        sys.exit("The parser rejects a module.")
    plain = cargo("differential_probe", TARGET)
    compiled = cargo("differential_probe", TARGET / "compiled", RASCAL_COMPILED=str(CODE))
    with ThreadPoolExecutor() as pool:
        expected = pool.map(lambda m: run(plain, m), modules)
        actual = pool.map(lambda m: run(compiled, m), modules)
        results = list(zip(modules, expected, actual))
    commands = failures = 0
    for module, left, right in results:
        if None in (left[-1:] + right[-1:]):
            length = min(len(left) - (left[-1] is None), len(right) - (right[-1] is None))
            left, right = left[:length], right[:length]
            print(f"\n{module.parent.name}/{module.name}: time limit after {length - 1} commands")
        length = max(len(left), len(right))
        missing = {"command": "exit", "result": None}
        left += [missing] * (length - len(left))
        right += [missing] * (length - len(right))
        commands += length - 1
        count = sum(differs(a, b) for a, b in zip(left, right))
        for a, b in zip(left, right):
            if differs(a, b):
                print(f"\n{module.parent.name}/{module.name}: {a['command']}")
                print("  interpreted:", json.dumps(a["result"]))
                print("  compiled:   ", json.dumps(b["result"]))
        failures += count > 0
    print(f"\n{len(modules)} modules, {commands} commands, {failures} modules with differences")
    sys.exit(failures > 0)


if __name__ == "__main__":
    main()
