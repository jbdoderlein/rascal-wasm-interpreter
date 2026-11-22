#!/usr/bin/env python3
"""Compare bootstrap metadata with the pinned JVM build."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PIN = "92135ec11c531a9d92697ba4ea158f16a496d119"


def main():
    revision = subprocess.check_output(
        ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"],
        text=True,
    ).strip()
    assert revision == PIN, revision
    classes = ROOT / "references/rascal/target/classes"
    dependencies = (ROOT / "experiments/checker-feasibility/build/classpath.txt").read_text().strip()
    classpath = os.pathsep.join([str(classes), dependencies])
    with tempfile.TemporaryDirectory(prefix="bootstrap-jvm-") as temporary:
        for module in HERE.glob("bootstrap-Bootstrap*.rsc"):
            (Path(temporary) / module.name.removeprefix("bootstrap-")).write_text(module.read_text())
        source = Path(temporary) / "ReferenceProbe.java"
        java = (ROOT / "experiments/reference/ReferenceProbe.java").read_text()
        java = java.replace("boolean freshSession;", "boolean freshSession; Boolean expectedBootstrap;")
        java = java.replace("boolean passed;", "boolean passed; Boolean bootstrap;")
        java = java.replace("result.actual = value.getValue()", """if (test.expectedBootstrap != null) {
                    String module = test.command.substring(7, test.command.length() - 1);
                    result.bootstrap = evaluator.getHeap().getModule(module).getBootstrap();
                    if (!result.bootstrap.equals(test.expectedBootstrap)) throw new IllegalStateException("Bootstrap flag mismatch");
                }
                result.actual = value.getValue()""")
        source.write_text(java)
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", temporary, str(source)], check=True, timeout=60)
        result = subprocess.run([
            "java", "-Xmx2g", "-cp", os.pathsep.join([temporary, classpath]),
            "ReferenceProbe", str(HERE / "bootstrap-cases.json"),
            temporary,
            str(HERE / "bootstrap-reference-results.json"), str(classes), temporary,
        ], timeout=180)
    print(json.dumps({"revision": revision, "exitCode": result.returncode}))
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
