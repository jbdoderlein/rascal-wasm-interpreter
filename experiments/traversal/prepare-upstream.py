"""Prepare selected upstream test declarations without changing their bodies."""
from pathlib import Path
import hashlib
import json
import re

root = Path(__file__).resolve().parents[2]
reference = root / 'stdlib/lang/rascal/tests/functionality'
accumulation = (reference / 'Accumulating.rsc').read_text()
accumulation = accumulation.replace('module lang::rascal::tests::functionality::Accumulating', 'module traversal::UpstreamAccumulating')
accumulation = re.sub(r'\btest(?=\s+bool\s+)', '', accumulation)
(root / 'experiments/traversal/UpstreamAccumulating.rsc').write_text(accumulation)

original = (reference / 'Visit1.rsc').read_text()
names = ['visit1a', 'visit2a', 'visit3a', 'visit4a', 'visit14']
functions = []
for name in names:
    match = re.search(r'\btest\s+bool\s+' + name + r'\s*\(', original)
    start = original.index('bool', match.start())
    body = original.index('{', match.end())
    depth = 0
    # These selected bodies have balanced comment braces and no string-literal braces.
    for end in range(body, len(original)):
        if original[end] == '{':
            depth += 1
        elif original[end] == '}':
            depth -= 1
            if depth == 0:
                functions.append(original[start:end + 1])
                break
header = original[:original.index('module lang::')]
adt = re.search(r'^data ABCD[^;]*;', original, re.M).group(0)
visits = '/*\n' + header + '\n*/\nmodule traversal::UpstreamVisits\n' + adt + '\n\n' + '\n\n'.join(functions) + '\n'
(root / 'experiments/traversal/UpstreamVisits.rsc').write_text(visits)
metadata = {
    'adaptation': 'Only selected declarations and module wrappers; test modifiers removed; function bodies unchanged.',
    'original_sha256': {'rascal/src/org/rascalmpl/library/' + str(path.relative_to(root / 'stdlib')): hashlib.sha256(path.read_bytes()).hexdigest() for path in [reference / 'Accumulating.rsc', reference / 'Visit1.rsc']},
    'selected_visits': names,
}
(root / 'experiments/traversal/upstream-adapter.json').write_text(json.dumps(metadata, indent=2) + '\n')
