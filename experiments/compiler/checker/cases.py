"""Write the modules of the comparison as JSON files. See README.md.

Usage: cases.py RASCAL_CHECKOUT OUTPUT
A file has a list with the name of the entry module and the text of each module.
  library   modules of `stdlib`; the imports are type models
  own       `cases`: correct modules, type errors, missing imports, and syntax errors
  typepal   a component with all modules of TypePal
  pinned    the modules and the statements in the tests of the pinned checker
"""
import json
import pathlib
import re
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[2]
reference, output = map(pathlib.Path, sys.argv[1:])
LIBRARY = """Boolean Exception IO List ListRelation Map Message Node ParseTree Set String Type
Content analysis::graphs::Graph analysis::grammars::DefUse analysis::statistics::Frequency
lang::box::util::Tree2Box lang::json::IO lang::pico::HiFiDemo lang::rascal::grammar::Lookahead
lang::rascal::syntax::Rascal lang::xml::DOM util::Maybe util::Math util::Reflective util::SemVer
vis::Charts vis::Graphs""".split()
HEADER = re.compile(r"\s*(?:@\w+\{[^}]*\}\s*)*module\s+([\w:\\]+)")
STRING = re.compile(r'"((?:\\.|[^"\\])*)"', re.S)
total = 0


def write(name, entry, sources):
    global total
    total += 1
    path = output / f"{name}.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps([entry, sources]))


def module_name(text):
    return HEADER.match(text)[1].replace("\\", "")


def unescape(text):
    """The value of a Rascal string literal without interpolation. None: it has interpolation."""
    if re.search(r"(?<!\\)<", re.sub(r"\\\\", "", text)):
        return None
    text = re.sub(r"\n[ \t]*'", "\n", text)
    table = {"n": "\n", "t": "\t", "r": "\r"}
    return re.sub(r"\\(.)", lambda m: table.get(m[1], m[1]), text, flags=re.S)


for name in LIBRARY:
    path = root / "stdlib" / (name.replace("::", "/") + ".rsc")
    write(f"library/{name.replace('::', '-')}", name, {name: path.read_text()})
rich = (root / "experiments/compiler/inputs/Rich.rsc").read_text()
write("own/Rich", "Rich", {"Rich": rich})
for path in sorted((here / "cases").glob("*.rsc")):
    write(f"own/{path.stem}", path.stem, {path.stem: path.read_bytes().decode()})
for directory, entry in (("Cycle", "cycle::A"), ("Chain", "chain::Top")):
    texts = [path.read_text() for path in sorted((here / "cases" / directory).glob("*.rsc"))]
    write(f"own/{directory}", entry, {module_name(text): text for text in texts})
large = ["module Large", "import List;", "data T = t(int n);"]
for at in range(120):
    large.append(f"int f{at}(int n, list[T] ts) {{ x = n + {at}; return x + size(ts) + "
                 f"{f'f{at - 1}(x, ts)' if at else '0'}; }}")
write("own/Large", "Large", {"Large": "\n".join(large)})
typepal = {}
for path in sorted((root / "experiments/checker-feasibility/build/typepal").rglob("*.rsc")):
    text = path.read_text()
    if "/examples/" not in str(path) and "/tests/" not in str(path):
        typepal[module_name(text)] = text
write("typepal/Solver", "analysis::typepal::Solver", typepal)

tests = reference / "src/org/rascalmpl/compiler/lang/rascalcore/check/tests"
for path in sorted(tests.glob("*TCTests.rsc")):
    parts = re.split(r"^\s*test bool (\w+)", path.read_text(), flags=re.M)
    for name, body in zip(parts[1::2], parts[2::2]):
        body = re.sub(r"^\s*//.*", "", body, flags=re.M)
        texts = [text for text in map(unescape, STRING.findall(body)) if text]
        modules = [text for text in texts if HEADER.match(text)]
        if modules:
            sources = {module_name(text): text for text in modules}
            write(f"pinned/{path.stem}-{name}", module_name(modules[-1]), sources)
            continue
        statements = [unescape(text) for text in re.findall(r'\w\("((?:\\.|[^"\\])*)"', body)]
        for at, text in enumerate(filter(None, statements)):
            # The function composeModule of StaticTestingUtils.rsc.
            code = f"module TestModule\nvalue main(){{\n    {text}\n\n    return true;\n}}"
            write(f"pinned/{path.stem}-{name}{at or ''}", "TestModule", {"TestModule": code})
print(total, "cases")
