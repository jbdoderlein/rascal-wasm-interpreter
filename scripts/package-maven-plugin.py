#!/usr/bin/env python3
"""Build the Maven plugin from the runtime SDK. Install it in the local Maven repository with --install."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
PLUGIN = ROOT / 'maven-plugin'
NAMES = PLUGIN / 'library/names.tsv'


def update_names(rascal):
    """Read the library function names with JVM Rascal. Run this after a change of stdlib/."""
    subprocess.run(['java', '-jar', str(rascal.resolve()), 'rascalwasm::Names', str(ROOT / 'stdlib'), str(NAMES)],
                   cwd=PLUGIN / 'src/main/resources/rascal-wasm-check', stdin=subprocess.DEVNULL, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--install', action='store_true', help='Install the plugin in the local Maven repository.')
    parser.add_argument('--names', type=Path, metavar='RASCAL_JAR', help='Update library/names.tsv with this Rascal JAR.')
    args = parser.parse_args()
    runtime = ROOT / 'dist/runtime'
    if not runtime.is_dir():
        parser.error('Run scripts/package.py first.')
    if args.names:
        update_names(args.names)
    sdk = PLUGIN / 'target/sdk'
    if sdk.exists():
        shutil.rmtree(sdk)
    # The standard library is embedded in Wasm. The checker is not part of an application.
    shutil.copytree(runtime, sdk / 'runtime', ignore=lambda folder, names:
                    {'stdlib', 'checker'} & set(names) if Path(folder) == runtime else set())
    (sdk / 'web').mkdir()
    for name in ['isolation.js', 'isolation-worker.js']:
        shutil.copyfile(ROOT / 'site' / name, sdk / 'web' / name)
    shutil.copyfile(ROOT / 'stdlib/licenses/LICENSE.rascal', sdk / 'runtime/licenses/LICENSE.rascal')
    with (sdk / 'support.tsv').open('w') as output:
        subprocess.run(['cargo', 'run', '--locked', '--release', '--example', 'library_support', '--', str(NAMES)],
                       cwd=ROOT, stdout=output, check=True)
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    subprocess.run(['mvn', '-B', '-q', '-f', str(PLUGIN / 'pom.xml'), f'-Drevision={version}',
                    'install' if args.install else 'package'], check=True)
    print(f'Maven plugin {version}: {PLUGIN / "target"}')


if __name__ == '__main__':
    main()
