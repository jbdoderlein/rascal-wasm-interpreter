#!/usr/bin/env python3
"""Run the upstream issue examples on the pinned JVM build."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PIN = "01991b1c25ea380044ce082eac799ac8ab44cccc"


def main():
    revision = subprocess.check_output(
        ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"],
        text=True,
    ).strip()
    assert revision == PIN, revision
    classes = ROOT / "references/rascal/target/classes"
    dependencies = (ROOT / "experiments/checker-feasibility/build/classpath.txt").read_text().strip()
    classpath = os.pathsep.join([str(classes), dependencies])
    with tempfile.TemporaryDirectory(prefix="upstream-issues-jvm-") as temporary:
        for module in HERE.glob("*.rsc"):
            (Path(temporary) / module.name).write_text(module.read_text())
        source = Path(temporary) / "ReferenceProbe.java"
        source.write_text((ROOT / "experiments/reference/ReferenceProbe.java").read_text())
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", temporary, str(source)], check=True, timeout=60)
        result = subprocess.run([
            "java", "-Duser.timezone=Europe/Paris", "-Duser.language=en", "-Duser.country=US", "-Xmx2g", "-cp", os.pathsep.join([temporary, classpath]),
            "ReferenceProbe", str(HERE / "cases.json"),
            temporary,
            str(HERE / "reference-results.json"), str(classes), temporary,
        ], timeout=180)
    print(json.dumps({"revision": revision, "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
