#!/usr/bin/env python3
"""Check retained grammar values against the pinned JVM."""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / 'experiments/reference/build'
classpath = ':'.join([str(BUILD), str(ROOT / 'references/rascal/target/classes'),
                      (BUILD / 'classpath.txt').read_text().strip()])
subprocess.run(['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe',
                str(HERE / 'cases.json'), str(ROOT / 'examples'),
                str(HERE / 'results.json'), str(ROOT / 'references/rascal/target/classes'),
                str(ROOT / 'examples')], check=True)
