#!/usr/bin/env python3
"""Copy the JVM observations into cases.json as expectations. Keep nativeError and freshSession fields."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
cases = json.loads((HERE / 'cases.json').read_text())
observed = {r['name']: r for r in json.loads((HERE / 'reference-results.json').read_text())}
result = []
for case in cases:
    reference = observed[case['name']]
    record = {'name': case['name'], 'command': case['command']}
    if reference.get('error'):
        record['expectedError'] = reference['error']
    else:
        record['expected'] = reference['actual']
    for key in ('nativeError', 'unsupported', 'freshSession'):
        if key in case:
            record[key] = case[key]
    result.append(record)
(HERE / 'cases.json').write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
print(len(result))
