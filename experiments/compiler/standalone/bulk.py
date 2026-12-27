"""Compare one large standalone program with `rascal`. See README.md.

Usage: bulk.py RASCAL COMPILE_PROGRAM OUTPUT_DIRECTORY (differential | library)

differential: the commands of the modules in `differential/agree`.
library: the tests without parameters in `stdlib`.
The program does not contain the tests, the lines, and the modules that `compile_program`
rejects.
"""
import collections, os, pathlib, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
# This library test does not end, also in the interpreter.
ENDLESS = {"labelledWhileContinue"}


def body(calls):
    lines = [
        f'  if (first <= {at}) {{ println("{at}"); try println({call}); '
        f'catch problem: println("thrown <problem>"); }}'
        for at, call in enumerate(calls)
    ]
    return "void runAll(int first) {\n" + "\n".join(lines) + "\n}\n"


def differential():
    """Append the commands to each module."""
    for path in sorted((HERE.parent / "differential/agree").glob("*.rsc")):
        text = path.read_text()
        # These variables use names without a declaration, so no command could run.
        text = re.sub(r"^int init[A-D] = .*$", "", text, flags=re.M)
        calls = re.findall(r"^// > (.*);$", text, re.M)
        if "import IO;" not in text:
            text = re.sub(r"^(module \S+)", r"\1 import IO;", text, count=1, flags=re.M)
        yield path.stem, text + "\n", calls


def library():
    """Make one module for the tests of each library module."""
    stdlib = ROOT / "stdlib"
    for at, path in enumerate(sorted(stdlib.rglob("*.rsc"))):
        tests = re.findall(r"test bool \\?(\w+)\(\)", path.read_text())
        tests = [test for test in tests if test not in ENDLESS]
        if tests:
            name = "::".join("\\" + part for part in path.relative_to(stdlib).with_suffix("").parts)
            calls = [f"{name}::\\{test}()" for test in dict.fromkeys(tests)]
            yield f"Run{at}", f"module Run{at}\nimport {name};\nimport IO;\n", calls


def write(directory, modules):
    source = directory / "source"
    source.mkdir(parents=True, exist_ok=True)
    for old in source.glob("*.rsc"):
        old.unlink()
    for name, (text, calls) in modules.items():
        (source / f"{name}.rsc").write_text(text + (body(calls) if calls else ""))
    names = [name for name, (_, calls) in modules.items() if calls]
    imports = "".join(f"import {name};\n" for name in names)
    runs = "".join(f'  if (arguments[0] == "{n}") {n}::runAll(toInt(arguments[1]));\n' for n in names)
    main = source / "Main.rsc"
    main.write_text(
        f"module Main\nimport String;\n{imports}void main(list[str] arguments) {{\n{runs}}}\n"
    )
    return main


def owners(modules):
    """The modules that import each module, also through other modules."""
    found = collections.defaultdict(set)
    texts = {name: text for name, (text, _) in modules.items()}
    for path in (ROOT / "stdlib").rglob("*.rsc"):
        name = "::".join(path.relative_to(ROOT / "stdlib").with_suffix("").parts)
        texts[name] = path.read_text()
    for name, text in texts.items():
        for target in re.findall(r"\b(?:import|extend)\s+([\\\w:]+)\s*;", text):
            found[target.replace("\\", "")].add(name)
    return found


def compile_accepted(compiler, directory, modules):
    imported = owners(modules)
    while True:
        main = write(directory, modules)
        result = subprocess.run(
            [compiler, directory / "program", main, main.parent],
            capture_output=True, text=True, stdin=subprocess.DEVNULL,
        )
        if not result.returncode:
            print(result.stdout.strip())
            return
        removed = 0
        for line in dict.fromkeys(result.stderr.splitlines()):
            print("rejected:", line)
            place = line.rsplit(" at ", 1)[1]
            path, row, _ = place.rsplit(":", 2)
            path = path.split("/source/")[-1].removeprefix("stdlib:///").removesuffix(".rsc")
            path = path.replace("/", "::")
            users, pending = set(), [path]
            while pending:
                name = pending.pop()
                if name not in users:
                    users.add(name)
                    pending.extend(imported[name])
            function = re.search(r"cannot translate (\S+):", line)
            word = function and re.compile(rf"\b{re.escape(function[1])}\(")
            before = removed
            for name in users & modules.keys():
                text, calls = modules[name]
                kept = [call for call in calls if not (word and word.search(call))]
                lines = text.split("\n")
                call = int(row) - len(lines) - 1  # `body` writes one line before the calls.
                if name == path and 0 <= call < len(calls):
                    kept = [other for other in kept if other != calls[call]]
                elif name == path and int(row) <= len(lines):
                    removed += lines[int(row) - 1] != ""
                    lines[int(row) - 1] = ""
                removed += len(calls) - len(kept)
                modules[name] = "\n".join(lines), kept
            if removed == before and not (path in modules):
                for name in users & modules.keys():
                    del modules[name]
                    removed += 1
        if not removed:
            sys.exit("Nothing can be removed.")


def run(command, name, count):
    """Run all calls of a module. After an error that stops the program, continue."""
    output, first = [], 0
    while first < count:
        result = subprocess.run(
            [*command, name, str(first)], capture_output=True, text=True, stdin=subprocess.DEVNULL,
            cwd=ROOT,
        )
        lines = result.stdout.splitlines()
        output += [*lines, result.stderr.strip()]
        numbers = [int(line) for line in lines if line.isdigit()]
        if not result.returncode or not numbers:
            break
        first = max(first, *numbers) + 1
    return output


def main():
    rascal, compiler, directory, kind = sys.argv[1:]
    directory = pathlib.Path(directory).resolve()
    modules = {n: (t, c) for n, t, c in {"differential": differential, "library": library}[kind]()}
    total = len(modules)
    compile_accepted(compiler, directory, modules)
    environment = os.environ | {
        "RASCAL_STANDALONE": str(directory / "program"),
        "RASCAL_COMPILED": str(directory / "program/compiled.rs"),
        "RASCAL_LIBRARY": str(directory / "program/library.txt"),
        "RUSTFLAGS": "-Adead_code",
    }
    target = ROOT / "target/bulk"
    subprocess.run(
        ["cargo", "build", "--quiet", "--locked", "--release", "--manifest-path", ROOT / "Cargo.toml",
         "--target-dir", target, "--features", "standalone", "--example", "standalone"],
        env=environment, check=True, stdin=subprocess.DEVNULL,
    )
    reference = [rascal, "run", "--module", "Main", "--source", directory / "source", "--"]
    cases = [(name, len(calls)) for name, (_, calls) in modules.items() if calls]
    with ThreadPoolExecutor(4) as pool:
        expected = pool.map(lambda case: run(reference, *case), cases)
        actual = pool.map(lambda case: run([target / "release/examples/standalone"], *case), cases)
        results = list(zip(cases, expected, actual))
    different = 0
    for (name, _), left, right in results:
        if left != right:
            different += 1
            print("different:", name)
            for a, b in [(a, b) for a, b in zip(left, right) if a != b][:6]:
                print("  rascal:    ", a[:300], "\n  standalone:", b[:300])
    print(f"{total} modules, {len(modules)} accepted, {sum(c for _, c in cases)} calls, "
          f"{different} modules with differences")
    sys.exit(different > 0)


main()
