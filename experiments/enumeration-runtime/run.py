#!/usr/bin/env python3
"""Execute enumeration cases with the existing pinned JVM build."""
from pathlib import Path
import subprocess
import json

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
reference = root / "experiments/reference"
classpath = ":".join([
    str(reference / "build"),
    str(root / "references/rascal/target/classes"),
    (reference / "build/classpath.txt").read_text().strip(),
])
command = [
    "java", "-Xmx2g", "-cp", classpath, "ReferenceProbe",
    str(here / "cases.json"), str(here), str(here / "results.json"),
    str(root / "references/rascal/target/classes"), str(here),
]
(here / "environment.json").write_text(json.dumps({
    "reference_revision": subprocess.check_output(["git", "-C", str(root / "references/rascal"), "rev-parse", "HEAD"], text=True).strip(),
    "working_directory": str(root),
    "run_command": command,
    "evaluator_class_origin": str(root / "references/rascal/target/classes"),
    "origin_check": "ReferenceProbe checks the Evaluator class origin before it executes cases.",
}, indent=2) + "\n")
subprocess.run(command, cwd=root, check=True, timeout=60)
