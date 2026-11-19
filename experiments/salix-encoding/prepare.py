#!/usr/bin/env python3
"""Extract the Salix encoding test adapter. Keep function bodies unchanged."""
import hashlib
import json
from pathlib import Path

root = Path(__file__).resolve().parents[2]
source_path = root / 'libraries/salix/src/salix/Core.rsc'
source = source_path.read_text()
fragments = []
for prefix in ['alias Encoding =', 'Encoding state =', 'map[str, Encoding] apps =']:
    start = source.index(prefix)
    fragments.append(source[start:source.index(';', start) + 1])
start = source.index('void switchTo(')
end = source.index('//private void initViewContext', start)
fragments.append(source[start:end].rstrip())
start = source.index('private int _encode(')
end = source.index('// retrieve the actual function', start)
fragments.append(source[start:end].rstrip())
output = 'module SalixEncoding\n\n' + '\n\n'.join(fragments) + '\n'
(root / 'experiments/salix-encoding/SalixEncoding.rsc').write_text(output)
(root / 'experiments/salix-encoding/adapter.json').write_text(json.dumps({
    'reference': 'salix-core/src/main/rascal/salix/Core.rsc',
    'sha256': hashlib.sha256(source.encode()).hexdigest(),
    'kept': ['Encoding', 'state', 'apps', 'switchTo', 'switchFrom', '_encode', '_partial', 'partial (four overloads)'],
    'adaptation': 'Replace the module header. Omit imports, documentation tags, and unrelated declarations. Keep selected declarations and function bodies unchanged.',
}, indent=2) + '\n')
