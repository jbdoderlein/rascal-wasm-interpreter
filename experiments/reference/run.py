#!/usr/bin/env python3
"""Build the pinned JVM reference and execute fixed feasibility cases."""

import datetime
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE / "build"


def main():
    if not (ROOT / "references/rascal/pom.xml").is_file():
        print("The optional JVM reference is absent. Run python3 scripts/fetch-references.py first.", file=sys.stderr)
        return 1
    BUILD.mkdir(exist_ok=True)
    classpath_file = BUILD / "classpath.txt"
    build_command = [
        "mvn", "-B", "-f", str(ROOT / "references/rascal/pom.xml"),
        "-Drascal.compile.skip", "-Drascal.tutor.skip", "-DskipTests",
        "-Dlicense.skip=true", "compile", "dependency:build-classpath",
        f"-Dmdep.outputFile={classpath_file}",
    ]
    with (BUILD / "maven.log").open("w") as log:
        result = subprocess.run(build_command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, timeout=300)
    if result.returncode:
        print(f"Reference build failed. Read {BUILD / 'maven.log'}", file=sys.stderr)
        return result.returncode

    classpath = os.pathsep.join([
        str(ROOT / "references/rascal/target/classes"), classpath_file.read_text().strip(),
    ])
    compile_command = [
        "javac", "--release", "11", "-cp", classpath,
        "-d", str(BUILD), str(HERE / "ReferenceProbe.java"),
    ]
    subprocess.run(compile_command, cwd=ROOT, check=True, timeout=60)
    run_command = [
        "java", "-Xmx2g", "-cp", os.pathsep.join([str(BUILD), classpath]),
        "ReferenceProbe", str(HERE / "cases.json"), str(HERE / "modules"),
        str(HERE / "results.json"), str(ROOT / "references/rascal/target/classes"), str(ROOT / "examples"),
    ]
    environment = {
        "date_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "reference_revision": subprocess.check_output(
            ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True
        ).strip(),
        "reference_changes": subprocess.check_output(
            ["git", "-C", str(ROOT / "references/rascal"), "status", "--short"], text=True
        ).strip(),
        "java": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).strip(),
        "maven": subprocess.check_output(["mvn", "--version"], text=True).strip(),
        "build_command": build_command,
        "compile_command": compile_command,
        "run_command": run_command,
    }
    (HERE / "environment.json").write_text(json.dumps(environment, indent=2) + "\n")
    (HERE / "results.json").unlink(missing_ok=True)
    with (BUILD / "probe.log").open("w") as log:
        result = subprocess.run(run_command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, timeout=180)
    print((BUILD / "probe.log").read_text())
    if (HERE / "results.json").exists():
        cases = json.loads((HERE / "results.json").read_text())
        print(f"{sum(case['passed'] for case in cases)}/{len(cases)} observations match expectations.")
        for case in cases:
            if not case["passed"]:
                print(json.dumps(case, indent=2))
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
