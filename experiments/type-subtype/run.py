#!/usr/bin/env python3
"""Check bounded Type.subtype cases with the existing JVM probe."""
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUILD = ROOT / "experiments/reference/build"
TARGET = ROOT / "references/rascal/target/classes"
PIN = "01991b1c25ea380044ce082eac799ac8ab44cccc"


def normalize(value):
    if isinstance(value, str):
        return value.replace(str(ROOT), "${ROOT}")
    if isinstance(value, list):
        return [normalize(item) for item in value]
    if isinstance(value, dict):
        return {key: normalize(item) for key, item in value.items()}
    return value


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")


def main():
    revision = subprocess.check_output(["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True).strip()
    assert revision == PIN, "The reference revision differs from the pin."
    classpath = os.pathsep.join([str(BUILD), str(TARGET), (BUILD / "classpath.txt").read_text().strip()])
    output = HERE / "observations.json"
    # ReferenceProbe checks that Evaluator loads from TARGET.
    command = ["java", "-Xmx2g", "-cp", classpath, "ReferenceProbe", str(HERE / "cases.json"),
               str(HERE), str(output), str(TARGET), str(HERE)]
    output.unlink(missing_ok=True)
    process = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=120)
    log = normalize(process.stdout + process.stderr)
    (HERE / "probe.log").write_text(log)
    assert output.exists(), log
    observed = normalize(json.loads(output.read_text()))
    write_json(output, observed)
    assert process.returncode == 0, log
    cases = json.loads((HERE / "cases.json").read_text())
    assert len(cases) == len(observed) == 18
    for case, row in zip(cases, observed):
        assert case["name"] == row["name"] and row["passed"], row
        if "expectedError" in case:
            assert row["error"] == case["expectedError"], row
            assert row["actual"] == case["expectedErrorMessage"], row
            assert row.get("errorLocation") == case.get("expectedErrorLocation"), row
        else:
            assert "error" not in row and row["actual"] == case["expected"], row
    baseline = HERE / "results.json"
    if baseline.exists():
        assert observed == json.loads(baseline.read_text()), "The exact results changed."
    write_json(baseline, observed)
    write_json(HERE / "environment.json", {
        "reference_revision": revision,
        "java_version": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).strip(),
        "command": normalize(command),
        "guard": "Existing ReferenceProbe requires Evaluator to load from references/rascal/target/classes.",
        "setup_commands": 2,
        "comparison_cases": 16,
        "reference_only_cases": 2,
        "verification_processes": 1,
    })
    for row in observed:
        print(f'{row["name"]}: {row.get("error", "value")} {row["actual"]}')
    print("Verified 16 comparisons and 2 setup commands in one JVM process.")


if __name__ == "__main__":
    main()
