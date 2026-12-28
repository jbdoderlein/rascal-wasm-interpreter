"""Compare the results of two checkers. See README.md.

Usage: compare.py DIRECTORY CASES SESSIONS EXPECTED ACTUAL
DIRECTORY contains `models`. CASES is the output of cases.py. EXPECTED and ACTUAL are commands
that get the paths of the cases as arguments and print the format of CheckerProgram.rsc.
The cases are divided into SESSIONS sessions, and the sessions run in parallel. Each session
checks its first five cases three times. A static error ends the program, so the rest of the
session starts again.
"""
import collections
import concurrent.futures
import json
import pathlib
import re
import shlex
import subprocess
import sys

directory, cases, sessions, *commands = sys.argv[1:]
models = pathlib.Path(directory).resolve() / "models"
sessions = int(sessions)


def run(command, paths):
    """The result of each path: the text and the time."""
    results = []
    while len(results) < len(paths):
        rest = paths[len(results):]
        done = subprocess.run([*shlex.split(command), *rest], cwd=models, text=True,
                              stdin=subprocess.DEVNULL, capture_output=True)
        if done.returncode not in (0, 1):
            # The program lost its output.
            sys.exit(f"{command}: exit status {done.returncode} in {rest}\n{done.stderr[-2000:]}")
        parts = re.split(r"^nanoseconds: (\d+)\n", done.stdout, flags=re.M)
        results += zip(parts[::2], map(int, parts[1::2]))
        if done.returncode:
            # The probe also writes the time of the start.
            error = re.sub(r"^start: .*\n", "", done.stderr, flags=re.M)
            results.append((parts[-1] + "static error: " + error, 0))
        elif len(results) < len(paths):
            sys.exit(f"{command}: the output is incomplete after {paths[len(results)]}")
    return results


def normal(text):
    """The parts without an order as collections, and the same source names in the errors."""
    text = re.sub(r"file://[^ |\"]*/sources/", "checker:///", text)
    try:
        data = json.loads(text)
    except json.JSONDecodeError:
        return text
    if isinstance(data, dict) and "diagnostics" in data:
        return {key: collections.Counter(json.dumps(item, sort_keys=True) for item in items)
                for key, items in data.items()}
    return data


def kind(text):
    try:
        data = json.loads(text)
    except json.JSONDecodeError:
        return "thrown value" if "thrown: " in text else "static error"
    if "diagnostics" not in data:
        return "unavailable import"
    errors = any(item["severity"] == "error" for item in data["diagnostics"])
    return "with errors" if errors else "without errors"


paths = [str(path.resolve()) for path in sorted(pathlib.Path(cases).rglob("*.json"))]
groups = [paths[at::sessions] for at in range(sessions)]
groups = [group + 2 * group[:5] for group in groups if group]
with concurrent.futures.ThreadPoolExecutor(sessions) as pool:
    expected, actual = [list(pool.map(lambda group: run(command, group), groups)) for command in commands]
for command, results in zip(commands, (expected, actual)):
    if not any(time for group in results for _, time in group):
        # Two programs that do not start have equal results.
        sys.exit(f"{command}: no check ended\n{results[0][0][0][-2000:]}")
kinds = collections.Counter()
different = orders = 0
times = [0, 0]
for group, left, right in zip(groups, expected, actual):
    for path, (a, before), (b, after) in zip(group, left, right):
        times[0] += before
        times[1] += after
        kinds[kind(a)] += 1
        if normal(a) != normal(b):
            different += 1
            print("DIFFERENT", path, a[:600], b[:600], sep="\n  ")
        elif a != b and "error" not in kind(a).split():
            orders += 1
print(f"{len(paths)} cases, {sum(kinds.values())} checks in {len(groups)} sessions: {different} different, "
      f"{orders} with another order")
print(", ".join(f"{count} {name}" for name, count in kinds.most_common()))
print(f"time of all checks: {times[0] / 1e9:.1f} s and {times[1] / 1e9:.1f} s")
sys.exit(different > 0)
