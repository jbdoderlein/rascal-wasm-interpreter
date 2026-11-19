"""Run each native case in a separate process. Limit each process to two seconds."""
import os
from pathlib import Path
import resource
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
PROFILE = "release" if "--release" in sys.argv else "debug"
BIN = ROOT / f"target/{PROFILE}/parser-candidate-probes"
CASES = [
    "left", "indirect", "ambiguous", "reference-ambiguity", "empty", "nullable",
    "nullable-present", "empty-alternatives", "layout", "precedence",
    "associativity", "invalid", "incomplete", "unicode-invalid", "dynamic",
    "cycle-empty", "cycle-a",
]


def limit():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_AS, (512 * 1024**2, 512 * 1024**2))


for candidate in ["earlgrey", "omnitool"]:
    for name in CASES:
        print(f"\n{candidate}/{name}", flush=True)
        try:
            result = subprocess.run(
                [str(BIN), candidate, name], capture_output=True, text=True,
                timeout=2, preexec_fn=limit,
            )
            print(f"exit={result.returncode}")
            print(result.stdout, end="")
            print(result.stderr, end="")
        except subprocess.TimeoutExpired as error:
            print("TIMEOUT after 2 seconds")
            print((error.stdout or b"").decode(), end="")
    for literal in ["ab", "λx"]:
        print(f"\n{candidate}/runtime-literal={literal}")
        result = subprocess.run(
            [str(BIN), candidate, "dynamic"], capture_output=True, text=True,
            timeout=2, preexec_fn=limit, env={**os.environ, "PROBE_LITERAL": literal},
        )
        print(f"exit={result.returncode}")
        print(result.stdout, end="")
        print(result.stderr, end="")
