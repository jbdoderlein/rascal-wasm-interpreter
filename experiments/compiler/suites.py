#!/usr/bin/env python3
"""Run the large suites with and without compiled code, and compare the results.

Use: suites.py [--only checker|upstream|native] [CHECKER_DIRECTORY]

CHECKER_DIRECTORY is `dist/runtime/checker` of an SDK build. Without it, the script does
not test the checker. This test also needs `references/rascal`. The output files are in
`target/suites`.

1. The Rascal checker, interpreted and compiled, with the cases of `checker/cases.py`.
2. Upstream tests, interpreted and with the compiled library.
3. Native tests, interpreted and with the compiled library.
4. The format and lint checks.

A difference in a case with the status `resource_limit` in the interpreter is not a
failure if the case passes in compiled code. Compiled code needs fewer steps.
"""
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/suites"
GROUPS = ["basic", "concrete", "functionality", "library", "modules"]
CARGO = ["--locked", "--release", "--manifest-path", str(ROOT / "Cargo.toml")]
failures = []


def call(command, name, compiled=None, check=True):
    environment = {k: v for k, v in os.environ.items() if k not in ("RASCAL_COMPILED", "CARGO_TARGET_DIR")}
    if compiled:
        environment["RASCAL_COMPILED"] = str(OUT / f"{compiled}.rs")
        environment["CARGO_TARGET_DIR"] = str(ROOT / "target" / f"compiled-{compiled}")
    result = subprocess.run([str(c) for c in command], cwd=ROOT, env=environment, text=True,
                            stdin=subprocess.DEVNULL, capture_output=True)
    (OUT / f"{name}.log").write_text(result.stdout + result.stderr)
    if check and result.returncode:
        sys.exit(f"{name} failed. See {OUT / name}.log")
    return result


def translate(name, inputs):
    call(["cargo", "build", *CARGO, "--example", "compile_modules"], "compiler")
    report = call([ROOT / "target/release/examples/compile_modules", OUT / f"{name}.rs", *inputs],
                  f"{name}-report").stdout
    print(name, "\n".join(report.splitlines()[-40:]), sep=": ", flush=True)


def upstream(compiled):
    kind = "compiled" if compiled else "interpreted"
    records = {}
    for group in GROUPS:
        output = OUT / f"{group}-{kind}.json"
        call([sys.executable, "experiments/upstream-tests/run.py", "--output", output, "--baseline",
              f"experiments/upstream-tests/reference-01991b1c25-{group}.json"],
             f"{group}-{kind}", compiled, check=False)
        for module in json.loads(output.read_text())["modules"]:
            records[module["path"], "load"] = module["load"].get("status")
            for test in module["tests"]:
                records[module["path"], test["name"], test["line"]] = test
    return records


def native(compiled):
    kind = "compiled" if compiled else "interpreted"
    name = f"native-{kind}"
    result = call(["cargo", "test", *CARGO, "--no-fail-fast"], name, compiled, check=False)
    counts = re.findall(r"^test result: .*?(\d+) passed; (\d+) failed", result.stdout, re.M)
    passed, failed = (sum(int(c[at]) for c in counts) for at in (0, 1))
    print(f"native tests, {kind}: {passed} pass, {failed} fail", flush=True)
    if failed or result.returncode or not passed:
        failures.append(name)


def checker(source):
    # The prepared modules must have the version of this runtime.
    here = ROOT / "experiments/compiler/checker"
    directory, cases = OUT / "checker/native", OUT / "checker/cases"
    call([sys.executable, here / "prepare.py", source, OUT / "checker"], "prepare")
    call([sys.executable, here / "cases.py", ROOT / "references/rascal", cases], "cases")
    translate("checker", [directory / "workspace.json"])
    probes = []
    for compiled in (None, "checker"):
        call(["cargo", "build", *CARGO, "--example", "compiler_probe"], "probe", compiled)
        target = ROOT / "target" / ("compiled-checker" if compiled else "")
        probes.append(f"{target / 'release/examples/compiler_probe'} {directory} --time")
    result = call([sys.executable, here / "compare.py", directory, cases, 8, *probes], "checker", check=False)
    print("checker, interpreted and compiled:", result.stdout, flush=True)
    if result.returncode:
        failures.append("checker")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", choices=["checker", "upstream", "native"])
    parser.add_argument("checker", nargs="?", type=Path)
    arguments = parser.parse_args()
    only = arguments.only
    if only == "checker" and not arguments.checker:
        parser.error("The checker comparison needs CHECKER_DIRECTORY.")
    OUT.mkdir(parents=True, exist_ok=True)
    if arguments.checker and only in (None, "checker"):
        checker(arguments.checker.resolve())
    if only != "checker":
        translate("stdlib", sorted((ROOT / "stdlib").rglob("*.rsc")))
    if only in (None, "upstream"):
        compare_upstream()
    if only in (None, "native"):
        native(None)
        native("stdlib")
    if not only and call(["./scripts/check.sh"], "check", check=False).returncode:
        failures.append("check.sh")
    print("failures:", failures or "none")
    sys.exit(bool(failures))


def compare_upstream():
    left, right = upstream(None), upstream("stdlib")
    different = [key for key in left.keys() | right.keys() if left.get(key) != right.get(key)]
    limits = 0
    for key in sorted(different, key=str):
        a, b = left.get(key), right.get(key)
        if isinstance(a, dict) and isinstance(b, dict) and (a["status"], b["status"]) == ("resource_limit", "passed"):
            limits += 1
        else:
            failures.append(f"upstream {key}")
            print("DIFFERENT", key, str(a)[:300], str(b)[:300], sep="\n  ")
    print(f"upstream tests: {len(left)} records, {len(different)} different, {limits} of them only by budget", flush=True)


if __name__ == "__main__":
    main()
