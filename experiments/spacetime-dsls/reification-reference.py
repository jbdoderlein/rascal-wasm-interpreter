#!/usr/bin/env python3
"""Compare constructor keyword reification with the pinned JVM."""
from pathlib import Path
import json
import os
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    classes = ROOT / "references/rascal/target/classes"
    dependencies = ROOT / "experiments/checker-feasibility/build/classpath.txt"
    classpath = os.pathsep.join([str(classes), dependencies.read_text().strip()])
    with TemporaryDirectory(prefix="rascal-reification-") as directory:
        build = Path(directory)
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", str(build),
                        str(ROOT / "experiments/reference/ReferenceProbe.java")],
                       check=True, timeout=60)
        command = ["java", "-Xmx2g", "-cp", os.pathsep.join([str(build), classpath]),
                   "ReferenceProbe", str(HERE / "reification-cases.json"),
                   str(HERE / "reification-modules"),
                   str(HERE / "reification-reference-results.json"), str(classes), str(ROOT / "stdlib")]
        with (HERE / "reification-reference.log").open("w") as log:
            result = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, timeout=180)
    if "[ERROR]" in (HERE / "reification-reference.log").read_text():
        raise RuntimeError("The pinned evaluator reported a module load error.")
    rows = json.loads((HERE / "reification-reference-results.json").read_text())
    print(json.dumps({"cases": len(rows), "passed": sum(row["passed"] for row in rows),
                      "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
