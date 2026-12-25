#!/usr/bin/env python3
"""Compare the interpreter with compiled code.

Use: run.py [DIRECTORY...]

Each module gives its commands in lines that start with `// > `. The commands of one
module share one session. The line `// edit NAME` changes the text of the module NAME,
so the evaluator interprets it. The comparison includes the value, the output, and the
kind, message, and location of an error.

- `agree`: both binaries must give the same results.
- `differ`: at least one command of each module gives different results. When the compiler
  is correct for a module, move the module to `agree`.
- `build`: rustc rejects the generated code. The default run does not include it.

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


def cargo(example, target, **variables):
    command = ["cargo", "build", "--locked", "--release", "--example", example]
    command += ["--manifest-path", str(ROOT / "Cargo.toml")]
    environment = {k: v for k, v in os.environ.items() if k != "RASCAL_COMPILED"}
    environment |= {"CARGO_TARGET_DIR": str(target), **variables}
    subprocess.run(command, env=environment, check=True, stdin=subprocess.DEVNULL)
    return target / "release/examples" / example


def run(binary, module):
    result = subprocess.run(
        [binary, module], capture_output=True, text=True, stdin=subprocess.DEVNULL
    )
    records = [json.loads(line) for line in result.stdout.splitlines()]
    if result.returncode:
        records.append({"command": "exit", "result": result.stderr.strip()[-600:]})
    return records


def main():
    groups = [Path(p).resolve() for p in sys.argv[1:]] or [HERE / "agree", HERE / "differ"]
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
    plain = cargo("differential_probe", TARGET)
    compiled = cargo("differential_probe", TARGET / "compiled", RASCAL_COMPILED=str(CODE))
    with ThreadPoolExecutor() as pool:
        expected = pool.map(lambda m: run(plain, m), modules)
        actual = pool.map(lambda m: run(compiled, m), modules)
        results = list(zip(modules, expected, actual))
    commands = failures = 0
    for module, left, right in results:
        length = max(len(left), len(right))
        missing = {"command": "exit", "result": None}
        left += [missing] * (length - len(left))
        right += [missing] * (length - len(right))
        commands += length - 1
        count = sum(a != b for a, b in zip(left, right))
        for a, b in zip(left, right):
            if a != b:
                print(f"\n{module.parent.name}/{module.name}: {a['command']}")
                print("  interpreted:", json.dumps(a["result"]))
                print("  compiled:   ", json.dumps(b["result"]))
        # `differ` keeps the confirmed differences.
        failures += (count == 0) == (module.parent.name == "differ")
    print(f"\n{len(modules)} modules, {commands} commands, {failures} unexpected modules")
    sys.exit(failures > 0)


if __name__ == "__main__":
    main()
