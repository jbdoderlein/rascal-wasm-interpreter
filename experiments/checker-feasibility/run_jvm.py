#!/usr/bin/env python3
"""Compare selected study cases with the pinned JVM evaluator."""
from pathlib import Path
import argparse
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE / 'build'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('cases', nargs='?', default='checker-jvm-cases.json')
    args = parser.parse_args()
    classes = ROOT / 'references/rascal/target/classes'
    classpath = os.pathsep.join([str(classes), (BUILD / 'classpath.txt').read_text().strip()])
    source = (ROOT / 'experiments/reference/ReferenceProbe.java').read_text().replace('public class ReferenceProbe', 'public class CheckerStudyProbe').replace('} catch (Exception failure) {', '} catch (Exception failure) {\n                failure.printStackTrace(System.err);')
    probe = BUILD / 'CheckerStudyProbe.java'
    probe.write_text(source)
    subprocess.run(['javac','--release','11','-cp',classpath,'-d',str(BUILD),str(probe)],check=True,timeout=60)
    output = HERE / args.cases.replace('-cases.json','-results.json')
    command = ['java','-Xmx2g','-cp',os.pathsep.join([str(BUILD),classpath]),'CheckerStudyProbe',str(HERE/args.cases),str(ROOT/'references/rascal/src/org/rascalmpl/compiler'),str(output),str(classes),str(BUILD/'typepal')]
    with (BUILD / args.cases.replace('-cases.json','-jvm.log')).open('w') as log:
        result = subprocess.run(command,stdout=log,stderr=subprocess.STDOUT,timeout=180)
    print(json.dumps({'output':output.relative_to(ROOT).as_posix(),'exitCode':result.returncode}))
    return result.returncode


if __name__ == '__main__':
    raise SystemExit(main())
