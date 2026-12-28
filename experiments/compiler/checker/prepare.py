"""Write the input files of the checker experiment. See README.md.

Usage: prepare.py CHECKER_DIRECTORY OUTPUT
CHECKER_DIRECTORY is `dist/runtime/checker` of `scripts/package.py --checker`.
OUTPUT gets one directory for each entry module:
  native  CheckerProgram.rsc. It reads the type models from the working directory.
  wasm    CheckerApplication.rsc. It reads the type models through the host.
Each directory contains `sources` for compile_program, and `workspace.json` and
`modules.prepared` for the interpreter. `texts.txt` names the modules with a type model. The
checker parses the text of such a module to find its name.
"""
import json
import pathlib
import shutil
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[2]
checker, output = (pathlib.Path(p).resolve() for p in sys.argv[1:])
names = [path.relative_to(checker / "models").with_suffix("").as_posix().replace("/", "::")
         for path in sorted((checker / "models").rglob("*.tpl"))]
output.mkdir(parents=True, exist_ok=True)
(output / "texts.txt").write_text("\n".join(names))
MODELS = "|project://checker-models/|"

for kind, file in (("native", here / "CheckerProgram.rsc"), ("wasm", root / "browser/checker/CheckerApplication.rsc")):
    directory = output / kind
    shutil.rmtree(directory, ignore_errors=True)
    modules = json.loads((checker / "workspace.json").read_text())["modules"]
    entry = {"source": f"checker:///{file.name}", "code": file.read_text()}
    for module in modules:
        if kind == "native" and module["source"] == "checker:///BrowserChecker.rsc":
            # A native executable has no reader for project locations.
            assert module["code"].count(MODELS) == 1
            module["code"] = module["code"].replace(MODELS, "|cwd:///|")
    modules.append(entry)
    for module in modules:
        path = directory / "sources" / module["source"].removeprefix("checker:///")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(module["code"])
    workspace = directory / "workspace.json"
    workspace.write_text(json.dumps({"active": entry["source"], "modules": modules}))
    (directory / "models").symlink_to(checker / "models")
    subprocess.run(
        ["cargo", "run", "--quiet", "--locked", "--release", "--example", "prepare_modules", "--",
         workspace, directory / "modules.prepared"], cwd=root, check=True)
