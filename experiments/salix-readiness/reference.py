#!/usr/bin/env python3
"""Execute the Salix Counter reference with the existing pinned JVM build."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
reference = root / 'experiments/reference'
classpath = ':'.join([str(reference / 'build'), str(root / 'references/rascal/target/classes'), (reference / 'build/classpath.txt').read_text().strip()])
subprocess.run(['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(here / 'cases.json'), str(here), str(here / 'jvm-results.json'), str(root / 'references/rascal/target/classes'), str(root / 'references/salix-core/src/main/rascal')], cwd=root, check=True, timeout=120)
