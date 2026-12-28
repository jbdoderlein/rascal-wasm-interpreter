"""Write the input files of the checker experiment. See README.md.

Usage: prepare.py CHECKER_DIRECTORY OUTPUT
CHECKER_DIRECTORY is `target/checker-sdk` of `scripts/package.py --checker`.
OUTPUT gets one directory for each entry module:
  native  CheckerProgram.rsc. It reads the type models from the working directory.
  wasm    CheckerApplication.rsc. It reads the type models through the host.
Each directory contains `sources` for compile_program, and `workspace.json` and
`modules.prepared` for the interpreter.
"""
import json
import pathlib
import shutil
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[2]
checker, output = (pathlib.Path(p).resolve() for p in sys.argv[1:])
output.mkdir(parents=True, exist_ok=True)
MODELS = "|project://checker-models/|"

for kind, name in (("native", "CheckerProgram"), ("wasm", "CheckerApplication")):
    directory = output / kind
    shutil.rmtree(directory, ignore_errors=True)
    sources = directory / "sources"
    shutil.copytree(checker / "sources", sources)
    if kind == "native":
        (sources / "CheckerApplication.rsc").unlink()
        shutil.copy(here / f"{name}.rsc", sources)
        # A native executable has no reader for project locations.
        entry = sources / "BrowserChecker.rsc"
        code = entry.read_text()
        assert code.count(MODELS) == 1
        entry.write_text(code.replace(MODELS, "|cwd:///|"))
    modules = [{"source": f"checker:///{path.relative_to(sources).as_posix()}", "code": path.read_text()}
               for path in sorted(sources.rglob("*.rsc"))]
    workspace = directory / "workspace.json"
    workspace.write_text(json.dumps({"active": f"checker:///{name}.rsc", "modules": modules}))
    (directory / "models").symlink_to(checker / "package/models")
    subprocess.run(
        ["cargo", "run", "--quiet", "--locked", "--release", "--example", "prepare_modules", "--",
         workspace, directory / "modules.prepared"], cwd=root, check=True)
