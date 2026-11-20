#!/usr/bin/env python3
"""Compare Message.write with the pinned JVM evaluator."""
from pathlib import Path
import json
import os
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE / 'build/messages'


def main():
    started = time.monotonic()
    BUILD.mkdir(parents=True, exist_ok=True)
    classes = ROOT / 'references/rascal/target/classes'
    dependencies = ROOT / 'experiments/checker-feasibility/build/classpath.txt'
    classpath = os.pathsep.join([str(classes), dependencies.read_text().strip()])
    probe = (ROOT / 'experiments/reference/ReferenceProbe.java').read_text()
    probe = probe.replace('public class ReferenceProbe', 'class MessageProbe')
    probe = probe.replace('String errorLocation;', 'String errorLocation; String exceptionValue;')
    probe = probe.replace('} catch (Exception failure) {', """} catch (org.rascalmpl.exceptions.Throw failure) {
                result.exceptionValue = failure.getException().toString();
                result.error = ((io.usethesource.vallang.IConstructor) failure.getException()).getName();
                result.actual = failure.getMessage();
                result.errorLocation = failure.getLocation().toString();
                result.passed = test.expectedError != null && test.expectedError.equals(result.error);
            } catch (Exception failure) {""")
    source = BUILD / 'MessageProbe.java'
    source.write_text(probe)
    subprocess.run(['javac','--release','11','-cp',classpath,'-d',str(BUILD),str(source)],check=True,timeout=60)
    command = ['java','-Xmx2g','-cp',os.pathsep.join([str(BUILD),classpath]),'MessageProbe',str(HERE/'message-cases.json'),str(ROOT/'experiments/reference/modules'),str(HERE/'message-reference-results.json'),str(classes),str(ROOT/'stdlib')]
    evaluation_started = time.monotonic()
    with (BUILD/'message-reference.log').open('w') as log:
        result = subprocess.run(command,stdout=log,stderr=subprocess.STDOUT,timeout=120)
    evaluation_ms = round((time.monotonic() - evaluation_started) * 1000, 2)
    rows = json.loads((HERE/'message-reference-results.json').read_text())
    for row in rows:
        if row.get('errorLocation'):
            match = re.search(r'\|\((\d+),(\d+),<(\d+),(\d+)>,<(\d+),(\d+)>\)',row['errorLocation'])
            if match:
                offset,length,begin_line,begin_column,end_line,end_column = map(int,match.groups())
                row['sourceLocation']={'source':'test:///repl/'+row['name'],'offset':offset,'length':length,'begin':{'line':begin_line,'column':begin_column},'end':{'line':end_line,'column':end_column}}
    (HERE/'message-reference-results.json').write_text(json.dumps(rows,indent=2)+'\n')
    summary = {
        'revision': json.loads((ROOT/'stdlib/provenance.json').read_text())['revision'],
        'cases': len(rows),
        'passed': sum(row['passed'] for row in rows),
        'exitCode': result.returncode,
        'jvmEvaluationMs': evaluation_ms,
        'totalMs': round((time.monotonic() - started) * 1000, 2),
    }
    (HERE/'message-reference-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
    print(json.dumps(summary))
    return result.returncode


if __name__ == '__main__':
    raise SystemExit(main())
