#!/usr/bin/env python3
"""Check function resolution with the existing pinned JVM probe."""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUILD = ROOT / "experiments/reference/build"
TARGET = ROOT / "references/rascal/target/classes"
PIN = "92135ec11c531a9d92697ba4ea158f16a496d119"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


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


def artifacts():
    # Hash all compiled reference classes. Do not compile or edit the reference.
    tree = hashlib.sha256()
    classes = sorted(TARGET.rglob("*.class"))
    for path in classes:
        tree.update(str(path.relative_to(TARGET)).encode() + b"\0")
        tree.update(bytes.fromhex(digest(path)))
    dependencies = (BUILD / "classpath.txt").read_text().strip().split(os.pathsep)
    return {
        "probe_classes_sha256": {
            path.name: digest(path) for path in sorted(BUILD.glob("ReferenceProbe*.class"))
        },
        "probe_source_sha256": digest(ROOT / "experiments/reference/ReferenceProbe.java"),
        "target_class_count": len(classes),
        "target_classes_sha256": tree.hexdigest(),
        "classpath_sha256": digest(BUILD / "classpath.txt"),
        "dependencies_sha256": {normalize(path): digest(Path(path)) for path in dependencies},
    }


def inputs():
    paths = [HERE / "run.py", HERE / "cases.json", *sorted((HERE / "fixtures").glob("*.rsc"))]
    return {str(path.relative_to(HERE)): digest(path) for path in paths}


def exact_checks(cases, observed):
    assert len(cases) == len(observed) == 30, "Expected 30 ordered observations."
    for case, row in zip(cases, observed):
        assert row["name"] == case["name"]
        assert row["passed"], row
        if "expectedError" in case:
            assert row["error"] == case["expectedError"], row
            assert row["actual"] == case["expectedErrorMessage"], row
            assert row.get("errorLocation") == case.get("expectedErrorLocation"), row
        else:
            assert "error" not in row and row["actual"] == case["expected"], row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", action="store_true", help="Replace the baseline with JVM observations.")
    parser.add_argument("--repeat", type=int, default=3, help="Number of independent JVM runs (minimum 2).")
    args = parser.parse_args()
    assert args.repeat >= 2, "Use at least two independent JVM processes."
    revision = subprocess.check_output(["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True).strip()
    assert revision == PIN, "The reference revision differs from the pin."
    reference_changes = subprocess.check_output(["git", "-C", str(ROOT / "references/rascal"), "status", "--porcelain"], text=True).strip()
    assert not reference_changes, "The reference checkout has changes."
    before = artifacts()
    classpath = os.pathsep.join([str(BUILD), str(TARGET), (BUILD / "classpath.txt").read_text().strip()])
    output = HERE / "observations.json"
    command = ["java", "-Xmx2g", "-cp", classpath, "ReferenceProbe", str(HERE / "cases.json"),
               str(HERE / "fixtures"), str(output), str(TARGET), str(HERE / "fixtures")]
    if not args.record:
        environment = json.loads((HERE / "environment.json").read_text())
        assert before == environment["artifacts"], "The reference artifacts changed."
        assert inputs() == environment["inputs_sha256"], "The experiment inputs changed."
    cases = json.loads((HERE / "cases.json").read_text())
    baseline = None if args.record else json.loads((HERE / "results.json").read_text())
    logs = []
    for attempt in range(args.repeat + int(args.record)):
        output.unlink(missing_ok=True)
        process = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=120)
        logs.append(f"JVM process {attempt + 1}\n" + normalize(process.stdout + process.stderr))
        (HERE / "probe.log").write_text("\n".join(logs))
        assert output.exists(), logs[-1]
        observed = normalize(json.loads(output.read_text()))
        if args.record and attempt == 0:
            assert len(cases) == len(observed) == 30
            for case, row in zip(cases, observed):
                assert case["name"] == row["name"]
                for key in ["expected", "expectedError", "expectedErrorMessage", "expectedErrorLocation"]:
                    case.pop(key, None)
                if "error" in row:
                    case["expectedError"] = row["error"]
                    case["expectedErrorMessage"] = row["actual"]
                    if "errorLocation" in row:
                        case["expectedErrorLocation"] = row["errorLocation"]
                else:
                    case["expected"] = row["actual"]
            write_json(HERE / "cases.json", cases)
            continue
        assert process.returncode == 0, logs[-1]
        exact_checks(cases, observed)
        if baseline is None:
            baseline = observed
        assert observed == baseline, "Exact values, errors, or locations changed."
        write_json(output, observed)
    assert artifacts() == before, "The reference artifacts changed during execution."
    if args.record:
        write_json(HERE / "results.json", baseline)
        write_json(HERE / "environment.json", {
            "recorded_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "reference_revision": revision,
            "reference_changes": reference_changes,
            "java_version": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).strip(),
            "command": normalize(command),
            "artifacts": before,
            "inputs_sha256": inputs(),
            "observations": len(baseline),
            "verification_processes": args.repeat,
            "scope": "Pinned JVM observations. No Rust or Wasm comparison.",
        })
    for row in baseline:
        print(f'{row["name"]}: {row.get("error", "value")} {row["actual"]}')
    print(f"Verified 30 exact observations in {args.repeat} independent JVM processes.")


if __name__ == "__main__":
    main()
