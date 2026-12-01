#!/usr/bin/env python3
"""Check private type declarations with the existing pinned JVM probe."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BUILD = ROOT / "experiments/reference/build"
TARGET = ROOT / "references/rascal/target/classes"
PINNED_REVISION = "01991b1c25ea380044ce082eac799ac8ab44cccc"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def normalized(value):
    if isinstance(value, str):
        return value.replace(str(ROOT), "${ROOT}")
    if isinstance(value, list):
        return [normalized(item) for item in value]
    if isinstance(value, dict):
        return {key: normalized(item) for key, item in value.items()}
    return value


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", action="store_true", help="Record observed expectations, then verify them.")
    args = parser.parse_args()
    revision = subprocess.check_output(["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True).strip()
    assert revision == PINNED_REVISION, "The reference checkout is not the pinned revision."
    probe_hash = digest(BUILD / "ReferenceProbe.class")
    evaluator_hash = digest(TARGET / "org/rascalmpl/interpreter/Evaluator.class")
    if not args.record:
        environment = json.loads((HERE / "environment.json").read_text())
        assert environment["probe_sha256"] == probe_hash, "The existing probe class changed."
        assert environment["evaluator_sha256"] == evaluator_hash, "The existing evaluator class changed."
    classpath = ":".join([str(BUILD), str(TARGET), (BUILD / "classpath.txt").read_text().strip()])
    command = [
        "java", "-Xmx2g", "-cp", classpath, "ReferenceProbe",
        str(HERE / "cases.json"), str(HERE / "modules"),
        str(HERE / "observations.json"), str(TARGET), str(HERE / "modules"),
    ]

    def probe():
        # Remove stale output before each invocation.
        (HERE / "observations.json").unlink(missing_ok=True)
        process = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=120)
        if not (HERE / "observations.json").exists():
            raise RuntimeError(process.stdout + process.stderr)
        return process, normalized(json.loads((HERE / "observations.json").read_text()))

    process, observed = probe()
    if args.record:
        cases = json.loads((HERE / "cases.json").read_text())
        assert len(cases) == len(observed)
        for case, result in zip(cases, observed):
            assert case["name"] == result["name"]
            case.pop("expected", None)
            case.pop("expectedError", None)
            if "error" in result:
                case["expectedError"] = result["error"]
            else:
                case["expected"] = result["actual"]
        write_json(HERE / "cases.json", cases)
        process, observed = probe()
        assert process.returncode == 0, process.stdout + process.stderr
        write_json(HERE / "results.json", observed)
    assert process.returncode == 0, process.stdout + process.stderr
    assert all(row["passed"] for row in observed)
    assert observed == json.loads((HERE / "results.json").read_text()), "Exact values, errors, or locations changed."
    # Store normalized output so the checkout path is not part of the baseline.
    write_json(HERE / "observations.json", observed)
    files = [HERE / "cases.json", *sorted((HERE / "modules").glob("*.rsc"))]
    write_json(HERE / "environment.json", {
        "reference_revision": revision,
        "java_version": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).strip(),
        "command": normalized(command),
        "probe_sha256": probe_hash,
        "evaluator_sha256": evaluator_hash,
        "inputs_sha256": {str(path.relative_to(HERE)): digest(path) for path in files},
        "checks": len(observed),
        "exact_results_verified": True,
    })
    for row in observed:
        print(f'{row["name"]}: {row.get("error", "value")} {row["actual"]}')
    print(f"Verified {len(observed)} outcomes, including exact error messages and locations.")


if __name__ == "__main__":
    main()
