#!/usr/bin/env python3
"""Compare the code lines of this project with the pinned JVM implementation (D51).

Default: count this project with cloc and print a Markdown table.
`--record CHECKOUT`: count the Java of a Rascal checkout at the pinned revision and
write the reference file. The JVM count excludes the generated `ast/` package.
"""
import argparse
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REVISION = json.loads((ROOT / 'stdlib/provenance.json').read_text())['revision']
REFERENCE = ROOT / f'experiments/sloc/jvm-{REVISION[:10]}.json'
PROJECT = [('Runtime (`src/`)', ['src']), ('Tests and probes (`tests/`, `examples/`)', ['tests', 'examples'])]


def cloc(paths, cwd, *options):
    output = subprocess.check_output(['cloc', '--quiet', '--json', *options, *paths], cwd=cwd, text=True)
    data = json.loads(output)
    return {'files': data['SUM']['nFiles'], 'code': data['SUM']['code'], 'cloc': data['header']['cloc_version']}


def record(checkout):
    actual = subprocess.check_output(['git', '-C', checkout, 'rev-parse', 'HEAD'], text=True).strip()
    if actual != REVISION:
        raise SystemExit(f'The checkout is at {actual}, not at the pinned revision {REVISION}.')
    count = cloc(['src/org/rascalmpl'], checkout, '--include-lang=Java', '--exclude-dir=ast')
    REFERENCE.parent.mkdir(parents=True, exist_ok=True)
    REFERENCE.write_text(json.dumps({
        'revision': REVISION,
        'scope': 'Java under src/org/rascalmpl, without the generated ast/ package',
        **count,
    }, indent=2) + '\n')
    print(f'Wrote {REFERENCE.relative_to(ROOT)}: {count["code"]} code lines.')


def report():
    jvm = json.loads(REFERENCE.read_text())
    rows = [(name, cloc(paths, ROOT, '--include-lang=Rust')) for name, paths in PROJECT]
    print('## Code size\n')
    print('| Code base | Files | Code lines | Of the JVM |')
    print('| --- | ---: | ---: | ---: |')
    for (name, count), (_, paths) in zip(rows, PROJECT):
        # Only the runtime replaces the JVM implementation.
        share = f'{100 * count["code"] / jvm["code"]:.1f}%' if paths == ['src'] else '—'
        print(f'| {name} | {count["files"]} | {count["code"]} | {share} |')
    print(f'| Pinned JVM `{REVISION[:10]}` ({jvm["scope"]}) | {jvm["files"]} | {jvm["code"]} | 100% |')
    print(f'\nCounted with cloc {rows[0][1]["cloc"]}. The JVM count used cloc {jvm["cloc"]}.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--record', metavar='CHECKOUT', help='Count the pinned Rascal checkout.')
    arguments = parser.parse_args()
    if arguments.record:
        record(arguments.record)
    else:
        report()
