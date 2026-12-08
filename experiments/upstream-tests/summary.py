"""Write a Markdown coverage table from native upstream results and their JVM baselines.

Usage: summary.py GROUP BASELINE NATIVE [GROUP BASELINE NATIVE ...]
"""
import json
import sys
from collections import Counter
from pathlib import Path


def group_rows(baseline, native):
    reference = {m['path']: m for m in json.loads(Path(baseline).read_text())['modules']}
    counts, rows = Counter(), []
    for module in json.loads(Path(native).read_text())['modules']:
        statuses = Counter(t['status'] for t in module['tests'])
        counts.update(statuses)
        jvm = sum(t['status'] == 'passed' for t in reference[module['path']]['tests'])
        if statuses['passed'] < jvm:
            rows.append((module['path'].removeprefix('lang/rascal/tests/'), statuses['passed'], jvm,
                         module['load']['status']))
    jvm = sum(t['status'] == 'passed' for m in reference.values() for t in m['tests'])
    return counts, jvm, rows


def main(args):
    if not args or len(args) % 3:
        sys.exit(__doc__)
    groups = [args[i:i + 3] for i in range(0, len(args), 3)]
    total_native = total_jvm = 0
    lines = ['| Group | Native pass / JVM pass | Other native outcomes |', '| --- | ---: | --- |']
    details = []
    for name, baseline, native in groups:
        counts, jvm, rows = group_rows(baseline, native)
        total_native += counts['passed']
        total_jvm += jvm
        other = ', '.join(f'{status} {n}' for status, n in sorted(counts.items()) if status != 'passed')
        lines.append(f"| {name} | {counts['passed']} / {jvm} | {other} |")
        if rows:
            details += [f'### {name}', '', '| Module | Native / JVM | Load |', '| --- | ---: | --- |']
            details += [f'| `{p}` | {n} / {j} | {load} |' for p, n, j, load in sorted(rows, key=lambda r: r[1] / r[2])]
            details.append('')
    lines.append(f'| **Total** | **{total_native} / {total_jvm}** | |')
    print('\n'.join(['## Upstream Rascal tests', ''] + lines + ['', 'Modules below the JVM result:', ''] + details))


if __name__ == '__main__':
    main(sys.argv[1:])
