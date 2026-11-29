#!/usr/bin/env python3
"""Time the small-module checker phases in disposable source copies."""
import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
from hashlib import sha256
from zipfile import ZipFile

from prepare import MODEL_ARCHIVE, MODEL_RELEASE, MODEL_SHA256

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUILD = HERE / 'build'
STUDY = BUILD / 'phase-timings'
CHECKER = 'lang/rascalcore/check/Checker.rsc'
SOLVER = 'analysis/typepal/Solver.rsc'


def replace_once(code, old, new):
    if code.count(old) != 1:
        raise ValueError(f'Expected one occurrence of {old!r}')
    return code.replace(old, new)


def checkpoints(code, anchors):
    for mark, anchor in anchors:
        code = replace_once(code, anchor, f'\n    int {mark} = getNanoTime();' + anchor)
    return code


def log_line(kind, module, marks):
    intervals = ' '.join(f'<{end} - {start}>' for start, end in zip(marks, marks[1:]))
    return f'\n    println("CHECKER_PHASE {kind} <{module}> {intervals}");'


def instrument_checker(code):
    signature = 'tuple[TModel, ModuleStatus] rascalTModelComponent('
    before, remaining = code.split(signature, 1)
    body, after = remaining.split('// ---- rascalTModelForName', 1)
    body = checkpoints(body, [
        ('phaseComponentStart', '\n    pcfg = ms.pathConfig;'),
        ('phaseTreesReady', '\n    if(!isEmpty(idTrees)){'),
        ('phaseCollectorReady', '\n        for(str nm <- namedTrees){'),
        ('phaseWalkDone', '\n        tm = c.run();'),
        ('phaseModelReady', '\n        tm.paths =  ms.paths;'),
        ('phaseSolverDone', '\n        for(mid <- moduleIds){'),
        ('phaseMessagesDone', '\n        //iprintln(tm.messages);'),
    ])
    body = replace_once(body, '\n        tm.paths =  ms.paths;',
                        '\n        int phaseSolverReady = phaseModelReady;\n        tm.paths =  ms.paths;')
    body = replace_once(body, '\n            tm = s.run();',
                        '\n            phaseSolverReady = getNanoTime();\n            tm = s.run();')
    anchor = '\n        return <tm, ms>;\n    } else {'
    body = replace_once(body, anchor, log_line('component', 'modelName', [
        'phaseComponentStart', 'phaseTreesReady', 'phaseCollectorReady', 'phaseWalkDone',
        'phaseModelReady', 'phaseSolverReady', 'phaseSolverDone', 'phaseMessagesDone',
    ]) + anchor)
    return before + signature + body + '// ---- rascalTModelForName' + after


def instrument_solver(code):
    code = replace_once(code, 'import IO;', 'import IO;\nimport util::Benchmark;')
    code = checkpoints(code, [
        ('phaseSolveStart', '\n        tm = tm.config.preSolver(namedTrees, tm);'),
        ('phaseJobsReady', '\n        /****************** main solve loop'),
        ('phaseLoopDone', '\n        /****************** end of main solve loop'),
        ('phaseModelSolved', '\n        assertValidDefines(tm);'),
    ])
    anchor = 'assertValidUseDef(tm, thisSolver);\n        return tm;'
    return replace_once(code, anchor, 'assertValidUseDef(tm, thisSolver);\n        int phaseValidated = getNanoTime();' + log_line(
        'solver', 'tm.modelName', ['phaseSolveStart', 'phaseJobsReady', 'phaseLoopDone',
                                   'phaseModelSolved', 'phaseValidated'],
    ) + '\n        return tm;')


def instrument_probe(code, with_map):
    code = replace_once(code, 'import IO;', 'import IO;\nimport util::Benchmark;')
    code = checkpoints(code, [
        ('phaseProbeStart', '\n  loc root = |memory://checker-core-study/|;'),
        ('phaseParseStart', '\n  Module pt = parse(#Module, source, file);'),
        ('phaseParseDone', '\n  ms = newModuleStatus(rascalCompilerConfig(pcfg));'),
        ('phaseModelStart', '\n  <tm, _> = rascalTModelComponent({mid}, ms);'),
    ])
    anchor = '\n  return [<m.msg, m.at.offset, m.at.length, m.at.begin, m.at.end> | m <- tm.messages, m is error];'
    marks = ['phaseProbeStart', 'phaseParseStart', 'phaseParseDone', 'phaseModelStart']
    if with_map:
        code = code.replace('import IO;', 'import IO;\nimport ValueIO;\nimport analysis::typepal::TModel;')
        code = re.sub(r'(module Feasibility(?:Good|Bad)\\n)', r'\1import Map;\\n', code)
        load = '''
  loc dependency = moduleName2moduleId("Map");
  int phaseReadStart = getNanoTime();
  TModel model = readBinaryValueFile(#TModel, |project://checker-models/Map.tpl|);
  int phaseReadDone = getNanoTime();
  ms.tmodels[dependency] = model;
  ms = addProperty(dependency, ms, tpl_uptodate(), tpl_from_library(), tpl_saved());
  ms.paths = {<mid, importPath(), dependency>};'''
        code = replace_once(code, '\n    int phaseModelStart', load + '\n    int phaseModelStart')
        marks[3:3] = ['phaseReadStart', 'phaseReadDone']
    code = replace_once(code, anchor, log_line('probe', 'name', marks) + anchor)
    return code + '''
public value runCheckerPhases() {
  firstPair = solverResults();
  for (_ <- [0..5]) {
    value nextPair = solverResults();
    assert nextPair == firstPair;
  }
  return firstPair;
}
'''


def prepare(target, with_map):
    workspace = json.loads((BUILD / f'checker-solver-{target}-workspace.json').read_text())
    for module in workspace['modules']:
        if module['source'] == f'checker:///{CHECKER}':
            module['code'] = instrument_checker(module['code'])
        elif module['source'] == f'checker:///{SOLVER}':
            module['code'] = instrument_solver(module['code'])
        elif module['source'] == workspace['active']:
            module['code'] = instrument_probe(module['code'], with_map)
    path = STUDY / f'{target}.json'
    path.write_text(json.dumps(workspace))
    return workspace


def jvm_run(workspace, expected, cpu, map_file):
    overlay = STUDY / 'jvm-source'
    for module in workspace['modules']:
        source = module['source']
        if source == workspace['active']:
            relative = 'CheckerMemoryProbe.rsc'
        elif source in (f'checker:///{CHECKER}', f'checker:///{SOLVER}') or source.startswith('checker:///analysis/typepal/'):
            relative = source.removeprefix('checker:///')
        else:
            continue
        file = overlay / relative
        file.parent.mkdir(parents=True, exist_ok=True)
        text = module['code']
        if map_file and source == workspace['active']:
            text = replace_once(text, 'project://checker-models/Map.tpl', map_file.as_uri())
        file.write_text(text)
    cases = STUDY / 'jvm-cases.json'
    cases.write_text(json.dumps([
        {'name': 'import', 'command': 'import CheckerMemoryProbe;', 'expected': 'void'},
        {'name': 'phases', 'command': 'runCheckerPhases();', 'expected': expected},
    ]))
    classes = ROOT / 'references/rascal/target/classes'
    cp = os.pathsep.join([str(BUILD), str(classes), (BUILD / 'classpath.txt').read_text().strip()])
    probe = (ROOT / 'experiments/reference/ReferenceProbe.java').read_text().replace('public class ReferenceProbe', 'public class TimedCheckerProbe')
    probe = replace_once(probe, '            try {\n                var value = evaluator.eval',
                         '            try {\n                long started = System.nanoTime();\n                var value = evaluator.eval')
    probe = replace_once(probe, '                result.actual = value.getValue()',
                         '                System.err.println("CHECKER_COMMAND " + test.name + " " + (System.nanoTime() - started));\n                result.actual = value.getValue()')
    java_file = STUDY / 'TimedCheckerProbe.java'
    java_file.write_text(probe)
    subprocess.run(['javac', '--release', '11', '-cp', cp, '-d', str(BUILD), str(java_file)], check=True)
    return run(['taskset', '-c', cpu, 'java', '-Xmx2g', '-cp', cp, 'TimedCheckerProbe',
                str(cases), str(ROOT / 'references/rascal/src/org/rascalmpl/compiler'),
                str(STUDY / 'jvm-results.json'), str(classes), str(overlay)], 'jvm')


def run(command, target):
    print(f'Running {target}', flush=True)
    result = subprocess.run(['/usr/bin/time', '-f', 'CHECKER_RSS_KIB %M', *command],
                            capture_output=True, text=True, cwd=ROOT, timeout=160)
    (STUDY / f'{target}.stdout').write_text(result.stdout)
    (STUDY / f'{target}.stderr').write_text(result.stderr)
    result.check_returncode()
    return result


def parse_samples(text, with_map):
    records = re.findall(r'CHECKER_PHASE (\w+) (FeasibilityGood|FeasibilityBad) ([0-9 ]+)', text)
    keys = {
        'probe': ('memoryAndConfig', 'parseModule', 'prepareModuleStatus'),
        'component': ('locateModuleAndTree', 'prepareCollectorAndImports', 'collectTree',
                      'finalizeCollector', 'constructSolver', 'runSolver', 'attachDiagnostics'),
        'solver': ('initializeAndSchedule', 'fixedPointLoop', 'finalizeTypesAndMessages', 'validateDefines'),
    }
    if with_map:
        keys['probe'] = ('memoryAndConfig', 'parseModule', 'prepareModuleStatus', 'readBinaryModel', 'installBinaryModel')
    pairs = []
    for offset in range(0, len(records), 6):
        pair = {}
        for index, (kind, module, values) in enumerate(records[offset:offset + 6]):
            assert (kind, module) == (('solver', 'component', 'probe')[index % 3],
                                      ('FeasibilityGood', 'FeasibilityBad')[index // 3])
            assert len(values.split()) == len(keys[kind])
            for phase, value in zip(keys[kind], values.split()):
                pair[phase] = pair.get(phase, 0) + int(value)
        pairs.append(pair)
    assert len(pairs) == 6 and all(len(pair) == 14 + 2 * with_map for pair in pairs), records
    return {
        'pairsNanoseconds': pairs,
        'warmMedianNanoseconds': {key: statistics.median(pair[key] for pair in pairs[1:]) for key in pairs[0]},
    }


def main():
    global STUDY
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cpu', default='0', help='Logical CPU allowed by taskset')
    parser.add_argument('--map-model', action='store_true', help='Load the JVM Map.tpl on each check')
    parser.add_argument('--startup', action='store_true', help='Measure a fresh interpreter load without a check')
    args = parser.parse_args()
    if args.map_model:
        STUDY = BUILD / 'phase-timings-map'
    STUDY.mkdir(parents=True, exist_ok=True)
    model_file = None
    if args.map_model:
        assert sha256(MODEL_ARCHIVE.read_bytes()).hexdigest() == MODEL_SHA256
        model_file = STUDY / 'Map.tpl'
        with ZipFile(MODEL_ARCHIVE) as archive:
            model_file.write_bytes(archive.read('rascal/$Map.tpl'))
    native = prepare('native', args.map_model)
    prepare('browser', args.map_model)
    reference = json.loads((HERE / 'checker-memory-jvm.json').read_text())
    cases = {case['name']: case['actual'] for case in reference['cases']}
    expected = f"<{cases['memory-valid']},{cases['memory-invalid']}>"
    if args.map_model:
        expected = replace_once(expected, ',30,6,<2,8>,<2,14>', ',42,6,<3,8>,<3,14>')
    elapsed = {}
    jvm = jvm_run(native, expected, args.cpu, model_file)
    elapsed['jvm'] = parse_samples(jvm.stderr, args.map_model)
    elapsed['jvm']['importNanoseconds'] = int(re.search(r'CHECKER_COMMAND import (\d+)', jvm.stderr)[1])
    elapsed['jvm']['peakRssKiB'] = int(re.search(r'CHECKER_RSS_KIB (\d+)', jvm.stderr)[1])
    base = ['taskset', '-c', args.cpu]
    run_commands = {
        'native': base + ['prlimit', '--as=3221225472', '--stack=2097152', '--core=0',
                          'target/release/examples/checker_probe', 'load', str(STUDY / 'native.json'),
                          'runCheckerPhases();', '300000000'],
        'wasm': base + ['node', '--wasm-max-mem-pages=32768', 'experiments/repeated-syntax-types/wasm.cjs',
                        str(STUDY / 'browser.json'), 'runCheckerPhases();'],
    }
    for target, command in run_commands.items():
        if args.startup:
            startup_command = ['true;' if part == 'runCheckerPhases();' else part for part in command]
            started = run(startup_command, target + '-startup')
            startup = json.loads(started.stdout)
            assert startup['result']['diagnostic'] is None and startup['result']['value'] == 'true', startup
        if model_file:
            command.append(str(model_file.parent if target == 'native' else model_file))
        measured = run(command, target)
        result = json.loads(measured.stdout)
        assert result['result']['diagnostic'] is None and result['result']['value'] == expected, result
        elapsed[target] = parse_samples(result['result']['output'], args.map_model)
        elapsed[target]['peakRssKiB'] = int(re.search(r'CHECKER_RSS_KIB (\d+)', measured.stderr)[1])
        elapsed[target]['evaluationMilliseconds'] = result['elapsedMs']
        if args.startup:
            elapsed[target]['startupMilliseconds'] = startup['elapsedMs']
            elapsed[target]['startupPeakRssKiB'] = int(re.search(r'CHECKER_RSS_KIB (\d+)', started.stderr)[1])
        if 'linearMemoryBytes' in result:
            elapsed[target]['linearMemoryBytes'] = result['linearMemoryBytes']
    result = {'cpu': args.cpu, 'expectedResult': expected, 'measurements': elapsed,
              'mapModel': {'release': MODEL_RELEASE, 'sha256': sha256(model_file.read_bytes()).hexdigest()} if model_file else None}
    (STUDY / 'results.json').write_text(json.dumps(result, indent=2) + '\n')
    print(STUDY / 'results.json')


if __name__ == '__main__':
    main()
