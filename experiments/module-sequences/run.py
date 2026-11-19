"""Compare a long valid module and measure bounded original Salix source loads."""
from pathlib import Path
import hashlib
import json
import re
import subprocess

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
classpath = ":".join([
    str(root / "experiments/reference/build"),
    str(root / "references/rascal/target/classes"),
    (root / "experiments/reference/build/classpath.txt").read_text().strip(),
])
reference = [
    "java", "-Xmx2g", "-cp", classpath, "ReferenceProbe",
    str(here / "reference-cases.json"), str(here / "modules"),
    str(here / "reference-results.json"), str(root / "references/rascal/target/classes"),
    str(here / "modules"),
]
subprocess.run(reference, cwd=root, check=True, capture_output=True)
observed = json.loads((here / "reference-results.json").read_text())
assert len(observed) == 2 and all(row["passed"] for row in observed)

subprocess.run(["cargo", "build", "--release", "--example", "module_parse_probe"],
               cwd=root, check=True, capture_output=True)
native = []
for name in ["Core", "HTML"]:
    source = f"libraries/salix/src/salix/{name}.rsc"
    dependencies = ["libraries/salix/src/salix/Node.rsc"]
    if name=="HTML": dependencies.append("libraries/salix/src/salix/Core.rsc")
    command = ["/usr/bin/time", "-v", "target/release/examples/module_parse_probe", source, *dependencies]
    result = subprocess.run(command, cwd=root, check=True, capture_output=True,
                            text=True, timeout=60)
    report = json.loads(result.stdout)
    diagnostic = report["diagnostic"]
    assert diagnostic is None and report["module"]["name"]=="salix::"+name,report
    assert report["polls"] <= 15_000_000
    report["maximum_rss_kib"] = int(re.search(
        r"Maximum resident set size \(kbytes\): (\d+)", result.stderr).group(1))
    report["command"] = command
    report["source_sha256"] = hashlib.sha256((root / source).read_bytes()).hexdigest()
    native.append(report)
(here / "native-results.json").write_text(json.dumps(native, indent=2) + "\n")
environment = {
    "reference_command": reference,
    "reference_revision": subprocess.check_output(
        ["git", "-C", "references/rascal", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
    "salix_revision": subprocess.check_output(
        ["git", "-C", "references/salix-core", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
    "rustc": subprocess.check_output(["rustc", "--version"], cwd=root, text=True).strip(),
    "reference_checks": len(observed),
    "native_scope": "Module name lookup, complete source parsing, dependency loading, and initialization.",
}
(here / "environment.json").write_text(json.dumps(environment, indent=2) + "\n")
print(json.dumps(native, indent=2))
