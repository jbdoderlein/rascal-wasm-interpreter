#!/usr/bin/env python3
"""Run bounded extension checks against the pinned JVM classes."""
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent

def main():
    build = HERE / 'build'
    build.mkdir(exist_ok=True)
    cp = os.pathsep.join([str(ROOT / 'references/rascal/target/classes'), (ROOT / 'experiments/reference/build/classpath.txt').read_text().strip()])
    subprocess.run(['javac', '--release', '11', '-cp', cp, '-d', str(build), str(HERE / 'ModuleExtensionProbe.java')], check=True)
    result = subprocess.run(['java', '-Xmx2g', '-cp', str(build) + os.pathsep + cp, 'ModuleExtensionProbe', str(ROOT)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (HERE / 'reference.log').write_text(result.stdout)
    print(result.stdout)
    result.check_returncode()

if __name__ == '__main__':
    main()
