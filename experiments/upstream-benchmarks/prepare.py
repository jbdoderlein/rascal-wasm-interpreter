#!/usr/bin/env python3
"""Prepare pinned benchmark sources. Preserve the selected function bytes."""
import argparse
import difflib
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
GENERATED = HERE / 'generated'
REFERENCE = ROOT / 'references/rascal'
REVISION = '01991b1c25ea380044ce082eac799ac8ab44cccc'
BENCHMARKS = 'test/org/rascalmpl/benchmark/'
# These anchors describe edits to this revision only. They are not a Rascal parser.
SELECTED = {
    'Factorial/Factorial.rsc': {
        'module': 'Factorial::Factorial',
        'imports': ['IO', 'util::Benchmark'],
        'cuts': [('public void measure()', None, 'Remove the timing and output harness.')],
        'functions': ['int fac(int N)'] + [f'int fac({t} N)' for t in
            ['bool', 'real', 'str', 'loc', 'datetime', 'node', 'list[int]',
             'set[int]', 'map[int,int]', 'rel[int,int]'] + [f'D{c}' for c in 'ABCDEFGHIJ']],
        'interface': 'Retain all ten DA through DJ datatypes and their A() through J() constructors.',
    },
    'Fibonacci/Fibonacci.rsc': {
        'module': 'Fibonacci::Fibonacci',
        'imports': ['util::Benchmark', 'IO'],
        'cuts': [('public bool measure()', None, 'Remove the timing and output harness.')],
        'functions': ['int fib(int n)', 'bool testFibonacci()'],
        'interface': 'Retain the original recursive implementation and its original test function.',
    },
    'Reverse/Reverse.rsc': {
        'module': 'Reverse::Reverse',
        'imports': ['util::Math', 'util::Benchmark', 'IO'],
        'cuts': [('int SIZE = 100;', None, 'Remove SIZE, ITER, random input generation, measure, and main.')],
        'functions': ['list[int] rev (list[int] L)'],
        'interface': 'The caller supplies a deterministic list. Retain the typed splice pattern unchanged.',
    },
    'Visiting/visiting.rsc': {
        'module': 'Visiting::visiting',
        'imports': ['IO', 'util::Math', 'util::Benchmark'],
        'cuts': [
            ('public ColoredTree genTree(', 'public tuple[int, int, int] countAll(',
             'Remove the random tree generator. The caller supplies a deterministic tree.'),
            ('int work(){', None, 'Remove work, warmup, main, and their timing and output code.'),
        ],
        'functions': ['tuple[int, int, int] countAll(ColoredTree t)',
                      'ColoredTree allBlack(ColoredTree t)', 'ColoredTree swapAll(ColoredTree t)'],
        'interface': 'ColoredTree = leaf(int n) | red(ColoredTree left, ColoredTree right) | black(ColoredTree left, ColoredTree right) | green(ColoredTree left, ColoredTree right).',
    },
}
EXCLUDED = {
    'BubbleSort/BubbleSort.rsc': ('reference-no-sort',
        'The pinned JVM loads the unchanged module. bubble([3,2,1]) returns bubble([3,2,1]). The original ten-element descending input also remains unchanged. See generated/jvm-bubble-results.json. Do not replace the typed list pattern with splices, call sort, or add repeated rewriting.'),
    'Memoization/Fibonacci.rsc': ('unsupported',
        'The @memo function requires memoization. Do not remove the annotation or treat fibMemo as ordinary fib.'),
    'Visiting/ProdVersusType.rsc': ('deferred',
        'This workload requires Rascal module parsing, TypeVar concrete patterns, reflective loading, and an embedded timing loop. No equivalent prepared workload is established.'),
    'CompareShortestPath.rsc': ('deferred',
        'This workload requires util::PriorityQueue, graph library sources, mutable module state, and random input. The unused extractMinimum function also iterates over Q after Q became a PriorityQueue. Source validity remains unresolved.'),
    'RSF/RSFCalls.rsc': ('deferred',
        'The harness reads RSF resources through findResources and lang::rsf::IO. Resource setup and the selected graph operations need separate verification.'),
    'Matching/Sets.rsc': ('deferred',
        'The source combines random set timing with grammar transformations and historical grammar values. The source notes that its original grammar did not terminate. No isolated equivalent workload is established.'),
    'NestedOr.rsc': ('excluded-large',
        'The 236205-byte source contains nested condition search and a large expected result. Do not execute its body by default.'),
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def git(*args):
    return subprocess.check_output(['git', '-C', str(REFERENCE), *args])


def pinned(path):
    data = (REFERENCE / path).read_bytes()
    if data != git('show', f'{REVISION}:{path}'):
        raise ValueError(f'The source differs from the pinned revision: {path}')
    return data


def once(data, anchor):
    value = anchor.encode()
    if data.count(value) != 1:
        raise ValueError(f'The source anchor is not unique: {anchor}')
    return data.index(value)


def prepare(check=False):
    if git('rev-parse', 'HEAD').decode().strip() != REVISION:
        raise ValueError('The Rascal checkout does not use the required revision.')
    paths = sorted(p.relative_to(REFERENCE / BENCHMARKS).as_posix()
                   for p in (REFERENCE / BENCHMARKS).rglob('*.rsc'))
    if set(paths) != set(SELECTED) | set(EXCLUDED):
        raise ValueError('The benchmark inventory changed. Audit the new source files first.')
    outputs = {}
    records = []
    sources = []
    for relative in paths:
        path = BENCHMARKS + relative
        original = pinned(path)
        license_id = 'EPL-1.0' if b'Eclipse Public License v1.0' in original else 'BSD-2-Clause'
        record = {
            'upstream_path': 'rascal/' + path,
            'upstream_revision': REVISION,
            'upstream_blob': git('rev-parse', f'{REVISION}:{path}').decode().strip(),
            'upstream_sha256': sha256(original), 'upstream_bytes': len(original),
            'license': license_id,
            'license_basis': 'Embedded @license notice.' if b'@license{' in original
                             else 'No file notice. Apply the repository LICENSE.',
        }
        if relative not in SELECTED:
            record.update(status=EXCLUDED[relative][0], reason=EXCLUDED[relative][1])
            records.append(record)
            continue
        spec = SELECTED[relative]
        if b'module ' + spec['module'].encode() + b'\n' not in original:
            raise ValueError(f'The module declaration changed: {path}')
        edits = []
        for name in spec['imports']:
            anchor = f'import {name};\n'
            start = once(original, anchor)
            edits.append((start, start + len(anchor.encode()), 'Remove the unused harness import.'))
        for first, last, reason in spec['cuts']:
            start = once(original, first)
            end = len(original) if last is None else once(original, last)
            if end <= start:
                raise ValueError(f'The removal interval is invalid: {path}')
            edits.append((start, end, reason))
        edits.sort()
        prepared = bytearray()
        cursor = 0
        edit_records = []
        for start, end, reason in edits:
            if start < cursor:
                raise ValueError(f'The removal intervals overlap: {path}')
            prepared.extend(original[cursor:start])
            removed = original[start:end]
            edit_records.append({
                'operation': 'remove', 'start_byte': start, 'end_byte_exclusive': end,
                'start_line': original[:start].count(b'\n') + 1,
                'removed_sha256': sha256(removed), 'removed_text': removed.decode(), 'reason': reason,
            })
            cursor = end
        prepared.extend(original[cursor:])
        prepared = bytes(prepared)
        for function in spec['functions']:
            if ('public ' + function).encode() not in prepared:
                raise ValueError(f'The selected function is absent: {function}')
        module_path = 'modules/' + spec['module'].replace('::', '/') + '.rsc'
        uri = 'benchmark:///' + spec['module'].replace('::', '/') + '.rsc'
        outputs[GENERATED / module_path] = prepared
        sources.append({'source': uri, 'code': prepared.decode()})
        diff_path = 'diffs/' + relative + '.diff'
        outputs[GENERATED / diff_path] = ''.join(difflib.unified_diff(
            original.decode().splitlines(keepends=True), prepared.decode().splitlines(keepends=True),
            fromfile='rascal/' + path, tofile='generated/' + module_path)).encode()
        record.update(status='unsupported-native' if relative == 'Factorial/Factorial.rsc' else 'prepared',
                      module=spec['module'], source=uri,
                      prepared_path='generated/' + module_path,
                      prepared_sha256=sha256(prepared), functions=spec['functions'],
                      interface=spec['interface'], edits=edit_records,
                      diff='generated/' + diff_path,
                      preservation='Only the listed byte intervals are removed. All other bytes are unchanged.')
        if relative == 'Factorial/Factorial.rsc':
            record['native_observation'] = {
                'status': 'unsupported', 'kind': 'UnsupportedSyntax',
                'line': 43, 'declaration': 'public int fac(datetime N) = 0;',
                'evidence': 'generated/native-load-results.json',
                'limit': 'Observed with the existing release probe. The current-source harness must repeat this check.',
            }
        records.append(record)
    # The user requested this separate extraction after the full module failed to load.
    original = pinned(BENCHMARKS + 'Factorial/Factorial.rsc')
    original_name = 'module Factorial::Factorial'
    new_name = 'module Factorial::Core'
    cut = once(original, 'data DA = A();')
    core = original[:cut]
    core_edits = []
    for name in ['IO', 'util::Benchmark']:
        anchor = f'import {name};\n'
        start = once(original, anchor)
        core = core.replace(anchor.encode(), b'')
        core_edits.append({'operation': 'remove', 'start_byte': start,
                           'end_byte_exclusive': start + len(anchor),
                           'removed_text': anchor, 'removed_sha256': sha256(anchor.encode()),
                           'reason': 'Remove the unused harness import.'})
    core = core.replace(original_name.encode(), new_name.encode(), 1)
    core_edits.extend([
        {'operation': 'replace', 'start_byte': once(original, original_name),
         'end_byte_exclusive': once(original, original_name) + len(original_name),
         'removed_text': original_name, 'replacement_text': new_name,
         'reason': 'Give the extracted integer kernel a separate module name.'},
        {'operation': 'remove', 'start_byte': cut, 'end_byte_exclusive': len(original),
         'removed_text': original[cut:].decode(), 'removed_sha256': sha256(original[cut:]),
         'reason': 'Extract only the integer kernel. Remove datatypes, 20 overloads, the commented alternative, and the timing harness.'},
    ])
    kernel = original[once(original, 'public int fac(int N)\n'):cut].rstrip()
    if kernel not in core:
        raise ValueError('The extracted factorial function bytes changed.')
    core_path = 'modules/Factorial/Core.rsc'
    outputs[GENERATED / core_path] = core
    sources.append({'source': 'benchmark:///Factorial/Core.rsc', 'code': core.decode()})
    core_record = {k: v for k, v in next(r for r in records if r.get('module') == 'Factorial::Factorial').items()
                   if k.startswith('upstream_') or k in ['license', 'license_basis']}
    core_record.update(status='extracted-kernel', module='Factorial::Core',
                       source='benchmark:///Factorial/Core.rsc', prepared_path='generated/' + core_path,
                       prepared_sha256=sha256(core), functions=['int fac(int N)'],
                       interface='Only the original integer kernel. This module does not measure the original 21-overload dispatch workload.',
                       edits=sorted(core_edits, key=lambda edit: edit['start_byte']),
                       diff='generated/diffs/Factorial/Core.rsc.diff',
                       preservation='The integer function bytes and original license remain unchanged. The module name changes.')
    records.append(core_record)
    outputs[GENERATED / 'diffs/Factorial/Core.rsc.diff'] = ''.join(difflib.unified_diff(
        original.decode().splitlines(keepends=True), core.decode().splitlines(keepends=True),
        fromfile='rascal/' + BENCHMARKS + 'Factorial/Factorial.rsc',
        tofile='generated/' + core_path)).encode()
    sources.sort(key=lambda item: item['source'])
    catalog = {
        'reference_revision': REVISION,
        'scope': 'Source preparation only. This catalog does not claim native, Wasm, or JVM execution support.',
        'timing': 'The host controls timing, repetition, warmup, and deterministic inputs. No util::Benchmark dependency remains.',
        'library_acceleration': 'No selected body is replaced. These pure workloads establish no standard-library primitive candidate.',
        'modules': records,
    }
    outputs[HERE / 'catalog.json'] = (json.dumps(catalog, indent=2) + '\n').encode()
    workspace = {'active': sources[0]['source'], 'modules': sources}
    outputs[GENERATED / 'modules.json'] = (json.dumps(workspace, indent=2) + '\n').encode()
    outputs[GENERATED / 'LICENSE.rascal'] = pinned('LICENSE')
    for target, data in outputs.items():
        if check:
            if not target.is_file() or target.read_bytes() != data:
                raise ValueError(f'The generated file differs: {target.relative_to(ROOT)}')
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
    actual_modules = {p.relative_to(GENERATED).as_posix()
                      for p in (GENERATED / 'modules').rglob('*.rsc')}
    expected_modules = {str(p.relative_to(GENERATED)) for p in outputs if p.suffix == '.rsc'}
    if actual_modules != expected_modules:
        raise ValueError('The generated module directory contains unexpected source files.')
    print(json.dumps({'checked' if check else 'prepared': len(sources),
                      'excluded': len(EXCLUDED), 'reference_revision': REVISION}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Check all prepared bytes. Do not write files.')
    prepare(parser.parse_args().check)
