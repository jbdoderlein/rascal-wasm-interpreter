#!/usr/bin/env python3
"""Compare structural value matching with the pinned JVM."""
from pathlib import Path
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE / "build" / "matching"


def main():
    BUILD.mkdir(parents=True, exist_ok=True)
    classes = ROOT / "references/rascal/target/classes"
    dependencies = ROOT / "experiments/checker-feasibility/build/classpath.txt"
    classpath = os.pathsep.join([str(classes), dependencies.read_text().strip()])
    subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", str(BUILD),
                    str(ROOT / "experiments/reference/ReferenceProbe.java")],
                   check=True, timeout=60)
    command = ["java", "-Xmx2g", "-cp", os.pathsep.join([str(BUILD), classpath]),
               "ReferenceProbe", str(HERE / "matching-cases.json"),
               str(HERE / "matching-modules"),
               str(HERE / "matching-reference-results.json"), str(classes), str(ROOT / "stdlib")]
    with (BUILD / "reference.log").open("w") as log:
        result = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, timeout=180)
    rows = json.loads((HERE / "matching-reference-results.json").read_text())
    print(json.dumps({"cases": len(rows), "passed": sum(row["passed"] for row in rows),
                      "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
