#!/usr/bin/env python3
"""Compare grammar postfix binding with the pinned JVM build."""
import json
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PIN = "01991b1c25ea380044ce082eac799ac8ab44cccc"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generator", action="store_true", help="Record the separate JVM generator failure.")
    args = parser.parse_args()
    cases = "postfix-generator-cases.json" if args.generator else "postfix-cases.json"
    output = "postfix-generator-results.json" if args.generator else "postfix-reference-results.json"
    revision = subprocess.check_output(
        ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"],
        text=True,
    ).strip()
    assert revision == PIN, revision
    classes = ROOT / "references/rascal/target/classes"
    dependencies = (ROOT / "experiments/checker-feasibility/build/classpath.txt").read_text().strip()
    classpath = os.pathsep.join([str(classes), dependencies])
    with tempfile.TemporaryDirectory(prefix="postfix-jvm-") as temporary:
        source = Path(temporary) / "ReferenceProbe.java"
        java = (ROOT / "experiments/reference/ReferenceProbe.java").read_text()
        java = java.replace("catch (Exception failure)", "catch (Exception | org.rascalmpl.exceptions.ImplementationError failure)")
        source.write_text(java)
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", temporary, str(source)], check=True, timeout=60)
        result = subprocess.run([
            "java", "-Xmx2g", "-cp", os.pathsep.join([temporary, classpath]),
            "ReferenceProbe", str(HERE / cases),
            str(ROOT / "references/rascal/src/org/rascalmpl/compiler"),
            str(HERE / output), str(classes), temporary,
        ], timeout=180)
    print(json.dumps({"revision": revision, "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
