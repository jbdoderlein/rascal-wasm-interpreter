#!/usr/bin/env python3
"""Run bounded constructor cases against the existing pinned JVM build."""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "experiments/reference/build"
CLASSPATH = ":".join([
    str(BUILD), str(ROOT / "references/rascal/target/classes"),
    (BUILD / "classpath.txt").read_text().strip(),
])
subprocess.run([
    "java", "-Xmx2g", "-cp", CLASSPATH, "ReferenceProbe",
    str(HERE / "cases.json"), str(HERE / "modules"),
    str(HERE / "results.json"), str(ROOT / "references/rascal/target/classes"),
    str(ROOT / "examples"),
], check=True, timeout=120)
