#!/usr/bin/env python3
"""Measure public Module parser construction with the original official grammar."""
import hashlib
import json
from pathlib import Path
import resource
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def limits():
    resource.setrlimit(resource.RLIMIT_AS, (2 * 1024**3, 2 * 1024**3))


def main():
    subprocess.run(["cargo", "build", "--locked", "--release", "--example", "checker_probe"],
                   cwd=ROOT, check=True, timeout=120)
    grammar = ROOT / "stdlib/lang/rascal/syntax/Rascal.rsc"
    source = "stdlib:///lang/rascal/syntax/Rascal.rsc"
    active = "workspace:///Probe.rsc"
    workspace = {"active": active, "modules": [
        {"source": active, "code": 'module Probe import ParseTree; import lang::rascal::\\syntax::Rascal; value parseRoot()=parse(#Module,"module Empty",|test:///official-module-input|).prod.def;'},
        {"source": source, "code": grammar.read_text()}
    ]}
    with tempfile.TemporaryDirectory(prefix="module-source-") as temporary:
        path = Path(temporary) / "workspace.json"
        path.write_text(json.dumps(workspace))
        memory = Path(temporary) / "memory-kib.txt"
        result = subprocess.run(["/usr/bin/time", "-f", "%M", "-o", str(memory), str(ROOT / "target/release/examples/checker_probe"), "load",
                                 str(path), "parseRoot();", "10000000"], check=True, capture_output=True,
                                text=True, timeout=60, preexec_fn=limits)
        peak_resident_bytes = int(memory.read_text()) * 1024
    record = json.loads(result.stdout)
    record["peakResidentBytes"] = peak_resident_bytes
    record["sourceSha256"] = hashlib.sha256(grammar.read_bytes()).hexdigest()
    record["addressSpaceLimitBytes"] = 2 * 1024**3
    (HERE / "module-parser.json").write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps(record))


if __name__ == "__main__":
    main()
