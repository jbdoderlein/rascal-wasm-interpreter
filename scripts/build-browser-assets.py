#!/usr/bin/env python3
"""Copy the owned Salix client to an explicit application asset directory."""
from pathlib import Path
import argparse
import hashlib
import json
import shutil

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--output', required=True, type=Path, help='Application asset directory.')
args = parser.parse_args()
pack = root / 'libraries/salix'
source = pack / 'assets/salix/salix.js'
license_file = pack / 'licenses/LICENSE.salix'
# Read the inputs before creating output files.
records = [{'file': name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
           for path, name in [(source, 'salix.js'), (license_file, 'LICENSE.salix')]]
target = args.output / 'salix'
target.mkdir(parents=True, exist_ok=True)
shutil.copyfile(source, target / 'salix.js')
shutil.copyfile(license_file, target / 'LICENSE.salix')
(target / 'provenance.json').write_text(json.dumps(records, indent=2) + '\n')
