#!/usr/bin/env python3
"""Run the official grammar rules through the current native reader."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    dependencies = ROOT / "target/release/deps"
    libraries = {
        name: max(dependencies.glob(f"lib{name}*.rlib"), key=lambda path: path.stat().st_mtime)
        for name in ["rascal_wasm_interpreter", "serde_json"]
    }
    with tempfile.TemporaryDirectory(prefix="alternatives-reader-") as temporary:
        executable = str(Path(temporary) / "alternatives-reader")
        command = ["rustc", "--edition=2021", "-O", str(HERE / "alternatives-reader.rs"),
                   "-L", f"dependency={dependencies}"]
        for name, path in libraries.items():
            command.extend(["--extern", f"{name}={path}"])
        subprocess.run(command + ["-o", executable], check=True, timeout=60)
        result = subprocess.run(["/usr/bin/time", "-f", "%M", executable], cwd=ROOT,
                                capture_output=True, text=True, check=True, timeout=45)
    observation = json.loads(result.stdout)
    observation["peakProcessKiB"] = int(result.stderr.strip())
    source_path = ROOT / "stdlib/lang/rascal/syntax/Rascal.rsc"
    source = source_path.read_bytes()
    observation["source"] = str(source_path.relative_to(ROOT))
    observation["sourceSha256"] = hashlib.sha256(source).hexdigest()
    observation["referenceRevision"] = subprocess.check_output(
        ["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"], text=True
    ).strip()
    location = re.search(r"offset: (\d+)", observation["observation"])
    if location:
        text = source.decode()
        marker = "module lang::rascal::\\syntax::Rascal"
        offset = int(location[1]) - len("module AlternativesGrammarProbe\n") + text.index(marker) + len(marker)
        before = text[:offset]
        observation["originalLocation"] = {
            "offset": offset, "line": before.count("\n") + 1,
            "column": len(before.rsplit("\n", 1)[-1]),
        }
    output = json.dumps(observation, indent=2) + "\n"
    (HERE / "alternatives-reader-results.json").write_text(output)
    print(output, end="")


if __name__ == "__main__":
    main()
