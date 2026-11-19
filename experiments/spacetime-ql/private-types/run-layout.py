#!/usr/bin/env python3
"""Check three Layout calls against the unchanged sibling source."""
import argparse
import json
from pathlib import Path
import subprocess

from run import BUILD, HERE, ROOT, TARGET, PINNED_REVISION, digest, normalized, write_json

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--source-root", type=str, default=str(ROOT.parent / "spacetime/src/main/rascal"))
args = parser.parse_args()
source_root = Path(args.source_root).resolve()
layout = source_root / "spacetime/view/Layout.rsc"
source_hash = digest(layout)
assert "@memo=maximumSize(16)" in layout.read_text(), "The upstream memo annotation must remain present."
revision = subprocess.check_output(["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True).strip()
assert revision == PINNED_REVISION
environment = json.loads((HERE / "environment.json").read_text())
assert digest(BUILD / "ReferenceProbe.class") == environment["probe_sha256"]
assert digest(TARGET / "org/rascalmpl/interpreter/Evaluator.class") == environment["evaluator_sha256"]
classpath = ":".join([str(BUILD), str(TARGET), (BUILD / "classpath.txt").read_text().strip()])
command = [
    "java", "-Xmx2g", "-cp", classpath, "ReferenceProbe",
    str(HERE / "layout-cases.json"), str(HERE / "modules"),
    str(HERE / "layout-results.json"), str(TARGET), str(source_root),
]
(HERE / "layout-results.json").unlink(missing_ok=True)
process = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=120)
assert digest(layout) == source_hash, "The Layout source changed during the check."
assert process.returncode == 0, process.stdout + process.stderr
results = normalized(json.loads((HERE / "layout-results.json").read_text()))
assert len(results) == 4 and all(row["passed"] for row in results)
write_json(HERE / "layout-results.json", results)
write_json(HERE / "layout-environment.json", {
    "reference_revision": revision,
    "command": normalized(command),
    "source_root": str(source_root),
    "layout_sha256_before": source_hash,
    "layout_sha256_after": digest(layout),
    "memo_annotation_retained": True,
    "cases_sha256": digest(HERE / "layout-cases.json"),
    "probe_sha256": environment["probe_sha256"],
    "evaluator_sha256": environment["evaluator_sha256"],
    "checks": len(results),
})
print("Verified the Layout import and all three comparison calls. The upstream memo annotation remains present.")
