"""Write a Markdown report from native upstream results and their JVM baselines.

Usage: summary.py GROUP BASELINE NATIVE [GROUP BASELINE NATIVE ...]
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path


CATEGORIES = {
    'passed': 'Passed',
    'error': 'Error',
    'missing': 'Not implemented',
    'design': 'Unsupported by design',
}
SUITE_PREFIX = 'lang/rascal/tests/'
RULES = Path(__file__).with_name('coverage-classifications.json')


def classify(path, module, test, rules):
    if test['status'] == 'passed':
        return 'passed', '', '', ''
    if test['status'] == 'module_result_unavailable':
        return 'error', module['execution']['message'], '', 'module execution'
    stage = 'module load' if test['status'] == 'blocked_by_module' else ''
    observation = module['load'] if stage else test
    status = observation['status']
    diagnostic = observation.get('diagnostic') or {}
    message = diagnostic.get('message', '')
    for rule in rules:
        if (rule['message'] == message
                and rule.get('module', path) == path
                and ('tests' not in rule or test['name'] in rule['tests'])):
            return rule['category'], message, rule['reason'], stage
    if status == 'unsupported' and diagnostic.get('kind') != 'UnsupportedSyntax':
        return 'missing', message or status, '', stage
    if test['status'] == 'failed' and not message:
        message = f"Returned {test.get('value')!r}. Expected true."
    return 'error', message or status, '', stage


def group_rows(baseline, native, rules):
    ref = json.loads(Path(baseline).read_text())
    observed = json.loads(Path(native).read_text())
    if ref['revision'] != observed['revision']:
        raise ValueError(f'The native and JVM revisions differ in {native}.')
    reference = {m['path']: m for m in ref['modules']}
    counts, details = Counter(), defaultdict(list)
    for module in observed['modules']:
        full_path = module['path']
        path = full_path.removeprefix(SUITE_PREFIX).removesuffix('.rsc')
        expected = {(t['name'], t['line']): t['status'] for t in reference[full_path]['tests']}
        actual = {(t['name'], t['line']): t['reference'] for t in module['tests']}
        if expected != actual:
            raise ValueError(f'The native and JVM test records differ for {full_path} in {native}.')
        for test in module['tests']:
            if test['reference'] != 'passed':
                counts['not_compared'] += 1
                continue
            category, message, reason, stage = classify(path, module, test, rules)
            counts[category] += 1
            if category != 'passed':
                details[category, path, message, reason, stage].append(
                    (test['line'], test['name'])
                )
    return counts, details


def cell(value):
    return ' '.join(value.split()).replace('|', '&#124;').replace('<', '&lt;')


def main(args):
    if not args or len(args) % 3:
        sys.exit(__doc__)
    rules = json.loads(RULES.read_text())
    total, details = Counter(), defaultdict(list)
    lines = [
        '## Upstream Rascal tests', '',
        '| Group | JVM passes | Passed | Error | Not implemented | Unsupported by design | Not compared |',
        '| --- | ---: | ---: | ---: | ---: | ---: | ---: |',
    ]
    for offset in range(0, len(args), 3):
        name, baseline, native = args[offset:offset + 3]
        counts, group_details = group_rows(baseline, native, rules)
        total.update(counts)
        lines.append(summary_row(name, counts))
        for key, tests in group_details.items():
            details[key].extend(tests)
    lines.append(summary_row('**Total**', total))
    lines += [
        '',
        'The four result columns account for tests that passed on the pinned JVM.',
        'Not compared includes ignored tests and cases without a stable JVM pass.',
    ]
    for category in ('error', 'missing', 'design'):
        lines += ['', f"### {CATEGORIES[category]}", '']
        rows = [(key, tests) for key, tests in details.items() if key[0] == category]
        if not rows:
            lines.append('None.')
            continue
        lines += [
            '| Module | Cases | Observation |',
            '| --- | --- | --- |',
        ]
        for (_, path, message, reason, stage), tests in sorted(
            rows, key=lambda row: (-len(row[1]), row[0])
        ):
            scope = (
                f'{len(tests)} blocked during {stage}'
                if stage else ', '.join(f'`{name}` ({line})' for line, name in sorted(tests))
            )
            detail = f'{message} {reason}' if reason else message
            lines.append(f'| `{path}` | {scope} | {cell(detail)} |')
    print('\n'.join(lines))


def summary_row(name, counts):
    outcomes = [counts[category] for category in CATEGORIES]
    cells = [name, sum(outcomes), *outcomes, counts['not_compared']]
    return '| ' + ' | '.join(map(str, cells)) + ' |'


if __name__ == '__main__':
    main(sys.argv[1:])
