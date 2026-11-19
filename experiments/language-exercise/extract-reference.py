#!/usr/bin/env python3
"""Extract the unchanged fixture and execute the compiled, pinned JVM reference."""

from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE / "build"
SOURCE = "modules/lang/rascal/tests/functionality/LanguageExercise.rsc"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def checked(condition, message):
    if not condition:
        raise RuntimeError(message)


def capture(command):
    return subprocess.check_output(
        command, cwd=ROOT, stderr=subprocess.STDOUT, text=True, timeout=60
    ).strip()


def run_logged(command, name, timeout):
    with (BUILD / name).open("w") as log:
        subprocess.run(
            command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT,
            check=True, timeout=timeout,
        )


def verify_inventory(expected_hash):
    inventory = json.loads((HERE / "inventory.json").read_text())
    source = (HERE / SOURCE).read_bytes().decode("utf-8")
    checked(inventory["source"] == SOURCE, "Inventory source differs")
    checked(inventory["sha256"] == expected_hash, "Inventory hash differs")
    previous_end = 0
    tests = []
    for index, item in enumerate(inventory["declarations"]):
        checked(item["id"] == f"decl-{index:03d}", "Declaration ID differs")
        start = item["offset"]
        end = start + item["length"]
        checked(previous_end <= start < end <= len(source), "Invalid declaration span")
        checked(source[start:end] == item["source"], "Source slice differs")
        checked(source.count("\n", 0, start) + 1 == item["line"], "Source line differs")
        if item["test"]:
            checked(item["source"].startswith("test "), "Test modifier differs")
            checked(item["command"] == item["source"][5:], "Test command differs")
            tests.append({"name": item["name"], "declaration": item["id"], "line": item["line"]})
        else:
            checked(item["command"] == item["source"], "Declaration command differs")
        previous_end = end
    checked(inventory["tests"] == tests and bool(tests), "Test inventory differs")
    consistency = json.loads((BUILD / "main-consistency.json").read_text())
    checked(consistency["status"] == "passed", "Main consistency check failed")
    checked(
        [{key: entry[key] for key in ("name", "declaration", "line")}
         for entry in consistency["entries"]] == tests,
        "Main entries differ from tests",
    )
    return inventory


def record_process_error(failure):
    path = HERE / "reference-results.json"
    if not path.exists():
        return
    results = json.loads(path.read_text())
    category = "Timeout" if isinstance(failure, subprocess.TimeoutExpired) else "ProcessError"
    for observation in [results["moduleImport"], *results["tests"]]:
        if observation.get("error") == "EvaluationIncomplete":
            observation["error"] = category
            observation["message"] = str(failure)
    path.write_text(json.dumps(results, indent=2) + "\n")


def main():
    BUILD.mkdir(exist_ok=True)
    baseline = json.loads((ROOT / "experiments/reference/baseline-environment.json").read_text())
    source = HERE / SOURCE
    source_hash = digest(source)
    revision = capture(["git", "-C", str(ROOT / "references/rascal"), "rev-parse", "HEAD"])
    checked(revision == baseline["reference_revision"], "Rascal revision differs from the pinned baseline")
    java_path = shutil.which("java")
    checked(java_path is not None, "Java is unavailable")
    java = Path(java_path).resolve()
    javac = java.with_name("javac")
    java_version = capture([str(java), "-version"])
    checked(java_version == baseline["java"], "JVM differs from the pinned baseline")
    classes = ROOT / "references/rascal/target/classes"
    classpath_path = ROOT / "experiments/reference/build/classpath.txt"
    checked((classes / "org/rascalmpl/interpreter/Evaluator.class").is_file(), "Compiled reference is unavailable")
    classpath = os.pathsep.join([str(classes), classpath_path.read_text().strip()])
    compile_command = [
        str(javac), "--release", "11", "-cp", classpath,
        "-d", str(BUILD), str(HERE / "ExerciseProbe.java"),
    ]
    command = [
        str(java), "-Xmx2g", "-cp", os.pathsep.join([str(BUILD), classpath]),
        "ExerciseProbe",
    ]
    extract_command = [*command, "extract", str(HERE), str(classes)]
    execute_command = [*command, "execute", str(HERE), str(classes)]
    environment = {
        "referenceRevision": revision,
        "referenceChanges": capture(["git", "-C", str(ROOT / "references/rascal"), "status", "--short"]),
        "java": java_version,
        "javac": capture([str(javac), "-version"]),
        "sourceSha256": digest(source),
        "classpathSha256": digest(classpath_path),
        "probeSha256": digest(HERE / "ExerciseProbe.java"),
        "launcherSha256": digest(Path(__file__)),
        "compiledClassSha256": {
            name: digest(classes / name) for name in (
                "org/rascalmpl/interpreter/Evaluator.class",
                "org/rascalmpl/library/lang/rascal/syntax/RascalParser.class",
            )
        },
        "compileCommand": compile_command,
        "extractCommand": extract_command,
        "executeCommand": execute_command,
        "timeoutsSeconds": {"compile": 60, "extract": 180, "execute": 180},
    }
    (BUILD / "environment.json").write_text(json.dumps(environment, indent=2) + "\n")
    run_logged(compile_command, "compile.log", 60)
    run_logged(extract_command, "extract.log", 180)
    inventory = verify_inventory(source_hash)
    print(f"Inventory ready: {len(inventory['declarations'])} declarations, {len(inventory['tests'])} tests", flush=True)
    try:
        run_logged(execute_command, "reference.log", 180)
    except (subprocess.TimeoutExpired, subprocess.CalledProcessError) as failure:
        record_process_error(failure)
        raise
    checked(digest(source) == source_hash, "Fixture changed during execution")
    results = json.loads((HERE / "reference-results.json").read_text())
    checked(results["sourceSha256"] == inventory["sha256"], "Reference hash differs")
    checked(
        [test["name"] for test in results["tests"]] == [test["name"] for test in inventory["tests"]],
        "Reference test names differ",
    )
    counts = dict(Counter(test["status"] for test in results["tests"]))
    print(f"Module import: {results['moduleImport']['status']}. Test results: {counts}")
    print("Source spans, commands, hashes, and main/test source lines passed verification.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as failure:
        print(f"Extraction failed: {failure}. Read {BUILD} for logs.", file=sys.stderr)
        sys.exit(1)
