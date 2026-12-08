#!/usr/bin/env python3
"""Compare parse forests and ambiguity exceptions with the pinned JVM build."""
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
    with tempfile.TemporaryDirectory(prefix="ambiguity-jvm-") as temporary:
        fixture_root = Path(temporary) / "inputs"
        fixture_root.mkdir()
        for fixture in (HERE / "fixtures").glob("*.txt"):
            (fixture_root / fixture.name).write_bytes(fixture.read_bytes())
        for module in HERE.glob("*.rsc"):
            code = module.read_text().replace("project://inline/", fixture_root.as_uri() + "/")
            (Path(temporary) / module.name).write_text(code)
        source = Path(temporary) / "ReferenceProbe.java"
        source.write_text((ROOT / "experiments/reference/ReferenceProbe.java").read_text())
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", temporary, str(source)], check=True, timeout=60)
        result = subprocess.run([
            "java", "-Xmx2g", "-cp", os.pathsep.join([temporary, classpath]),
            "ReferenceProbe", str(HERE / "cases.json"),
            temporary,
            str(HERE / "reference-results.json"), str(classes), temporary,
        ], timeout=180)
    print(json.dumps({"revision": revision, "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
