#!/usr/bin/env python3
"""Compare nested associativity groups with the pinned JVM build."""
import json
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PIN = "92135ec11c531a9d92697ba4ea158f16a496d119"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--ambiguity", action="store_true", help="Run only the JVM ambiguity-count controls.")
    mode.add_argument("--diagnostic", action="store_true", help="Run only the JVM diagnostic-location control.")
    args = parser.parse_args()
    cases = "groups-ambiguity-cases.json" if args.ambiguity else "groups-cases.json"
    output = "groups-ambiguity-results.json" if args.ambiguity else "groups-reference-results.json"
    if args.diagnostic:
        cases = "groups-diagnostic-cases.json"
        output = "groups-diagnostic-results.json"
    revision = subprocess.check_output(
        ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"],
        text=True,
    ).strip()
    assert revision == PIN, revision
    classes = ROOT / "references/rascal/target/classes"
    dependencies = (ROOT / "experiments/checker-feasibility/build/classpath.txt").read_text().strip()
    classpath = os.pathsep.join([str(classes), dependencies])
    with tempfile.TemporaryDirectory(prefix="groups-jvm-") as temporary:
        source = Path(temporary) / "ReferenceProbe.java"
        source.write_text((ROOT / "experiments/reference/ReferenceProbe.java").read_text())
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", temporary, str(source)], check=True, timeout=60)
        result = subprocess.run([
            "java", "-Xmx2g", "-cp", os.pathsep.join([temporary, classpath]),
            "ReferenceProbe", str(HERE / cases),
            str(ROOT / "references/rascal/src/org/rascalmpl/compiler"),
            str(HERE / output), str(classes), temporary,
        ], timeout=180)
    print(json.dumps({"revision": revision, "cases": cases, "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
