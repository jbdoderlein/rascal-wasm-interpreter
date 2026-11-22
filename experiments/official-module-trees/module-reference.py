#!/usr/bin/env python3
"""Record public Module trees with the pinned JVM interpreter."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PIN = "92135ec11c531a9d92697ba4ea158f16a496d119"


def write_summary():
    observations = json.loads((HERE / "module-reference-results.json").read_text())
    summary = []
    for record in observations:
        item = {key: record[key] for key in ["name", "entry", "uri", "sourceSha256", "elapsedMs"]}
        if "tree" in record:
            item.update({key: record[key] for key in ["type", "top", "yield", "production"]})
            item["location"] = record["tree"]["keywords"]["src"]
            if "functionInspection" in record:
                item["functionInspection"] = record["functionInspection"]
        else:
            item["exception"] = record["exception"]
        summary.append(item)
    (HERE / "module-reference-summary.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n")


def main():
    revision = subprocess.check_output(
        ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True,
    ).strip()
    assert revision == PIN, revision
    cases = json.loads((HERE / "module-corpus.json").read_text())
    for case in cases:
        assert hashlib.sha256(case["source"].encode()).hexdigest() == case["sourceSha256"]
    assert (ROOT / "stdlib/lang/rascal/syntax/Rascal.rsc").read_bytes() == (
        ROOT / "references/rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc"
    ).read_bytes()
    classes = ROOT / "references/rascal/target/classes"
    dependencies = (ROOT / "experiments/checker-feasibility/build/classpath.txt").read_text().strip()
    classpath = os.pathsep.join([str(classes), dependencies])
    with tempfile.TemporaryDirectory(prefix="module-trees-jvm-") as temporary:
        subprocess.run(["javac", "--release", "11", "-cp", classpath, "-d", temporary,
                        str(HERE / "ModuleTreeProbe.java")], check=True, timeout=60)
        subprocess.run([
            "java", "-Xmx2g", "-cp", os.pathsep.join([temporary, classpath]), "ModuleTreeProbe",
            str(HERE / "module-corpus.json"), str(HERE / "module-reference-results.json"),
            str(classes), str(ROOT / "references/rascal/src/org/rascalmpl/library"),
        ], check=True, timeout=240)
    manifest = {"revision": revision, "grammarSha256": hashlib.sha256(
        (ROOT / "stdlib/lang/rascal/syntax/Rascal.rsc").read_bytes()).hexdigest(),
        "corpusSha256": hashlib.sha256((HERE / "module-corpus.json").read_bytes()).hexdigest()}
    (HERE / "module-reference-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    write_summary()


if __name__ == "__main__":
    main()
