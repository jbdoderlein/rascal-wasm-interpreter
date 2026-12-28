#!/usr/bin/env python3
"""Publish a checker SDK and update the BetterRascal Pages pin."""
import argparse
from contextlib import contextmanager, ExitStack
import fcntl
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib

ROOT = Path(__file__).resolve().parents[1]
MAIN = 'refs/heads/main'
PAGES = Path('.github/workflows/pages.yml')


def run(directory, *args, capture=False):
    return subprocess.run(
        args, cwd=directory, check=True, text=True, capture_output=capture,
    ).stdout


def git(directory, *args):
    return run(directory, 'git', *args, capture=True).strip()


def repository(directory):
    def name(url):
        match = re.fullmatch(
            r'(?:https://github\.com/|git@github\.com:|ssh://git@github\.com/)'
            r'([\w.-]+/[\w.-]+?)(?:\.git)?', url,
        )
        if not match:
            raise ValueError(f'Origin must point to a GitHub repository in {directory}.')
        return match[1]

    fetch = name(git(directory, 'remote', 'get-url', 'origin'))
    push = name(git(directory, 'remote', 'get-url', '--push', 'origin'))
    if fetch.casefold() != push.casefold():
        raise ValueError(f'Origin fetch and push must point to the same repository in {directory}.')
    return fetch


def remote_refs(directory, tag=None):
    names = [MAIN]
    if tag:
        names += [f'refs/tags/{tag}', f'refs/tags/{tag}^{{}}']
    refs = {ref: oid for oid, ref in
            (line.split() for line in git(directory, 'ls-remote', 'origin', *names).splitlines())}
    if MAIN not in refs:
        raise ValueError(f'Origin has no main branch in {directory}.')
    tag_ref = f'refs/tags/{tag}'
    return refs[MAIN], refs.get(tag_ref + '^{}', refs.get(tag_ref))


def check_checkout(directory, remote_head):
    local = git(directory, 'rev-parse', MAIN)
    if local == remote_head:
        return
    check = subprocess.run(
        ['git', 'merge-base', '--is-ancestor', local, remote_head],
        cwd=directory, capture_output=True,
    )
    if check.returncode:
        raise ValueError(f'Local main must match or be behind origin/main in {directory}. '
                         'Fetch any missing commits and push or reconcile local commits first.')


def get_release(repo, tag):
    pages = json.loads(run(ROOT, 'gh', 'api', '--paginate', '--slurp',
                           f'repos/{repo}/releases?per_page=100', capture=True))
    matches = [release for page in pages for release in page if release['tag_name'] == tag]
    if len(matches) > 1:
        raise ValueError(f'GitHub returned several releases for {tag} in {repo}.')
    return matches[0] if matches else None


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def replace_once(path, pattern, replacement):
    text, count = re.subn(pattern, replacement, path.read_text(), flags=re.MULTILINE)
    if count != 1:
        raise ValueError(f'Expected one match for {pattern} in {path}.')
    path.write_text(text)


@contextmanager
def worktree(repository_path, directory, commit):
    git(repository_path, 'worktree', 'add', '--detach', str(directory), commit)
    try:
        yield directory
    finally:
        # The script owns this temporary worktree and its build outputs.
        git(repository_path, 'worktree', 'remove', '--force', str(directory))


def pin_sdk(directory, repo, tag, archive, checksum):
    workflow = directory / PAGES
    source = re.findall(r'^  RUNTIME_REPOSITORY: (\S+)$', workflow.read_text(), re.MULTILINE)
    if len(source) != 1 or source[0].casefold() != repo.casefold():
        raise ValueError(f'{workflow} must download its SDK from {repo}.')
    for key, value in {
        'RUNTIME_RELEASE': tag, 'RUNTIME_ARCHIVE': archive, 'RUNTIME_SHA256': checksum,
    }.items():
        replace_once(workflow, rf'^  {key}: \S+$', f'  {key}: {value}')
    replace_once(directory / 'docs/GITHUB_PAGES.md',
                 r'(It downloads the private `)v[0-9.]+(` runtime release)',
                 rf'\g<1>{tag}\2')


def prepare(runtime, ide, state, repo, version, runtime_base, ide_base, current):
    if not (runtime / 'references/rascal').is_dir():
        raise ValueError('Run scripts/fetch-references.py rascal before building the checker SDK.')
    tag = f'v{version}'
    archive = f'rascal-wasm-runtime-{version}.tar.gz'
    with tempfile.TemporaryDirectory(prefix='rascal-sdk-') as name, ExitStack() as stack:
        root = Path(name)
        sdk = stack.enter_context(worktree(runtime, root / 'sdk', runtime_base))
        app = stack.enter_context(worktree(ide, root / 'ide', ide_base))
        (sdk / 'references').symlink_to(runtime / 'references', target_is_directory=True)
        replace_once(sdk / 'Cargo.toml', rf'^version = "{re.escape(current)}"$',
                     f'version = "{version}"')
        replace_once(sdk / 'Cargo.lock',
                     rf'^(name = "rascal-wasm-interpreter"\n)version = "{re.escape(current)}"$',
                     rf'\g<1>version = "{version}"')
        run(sdk, sys.executable, 'scripts/package.py', '--checker')
        artifacts = sdk / 'dist/archives'
        checksum = digest(artifacts / archive)
        if json.loads((artifacts / 'checksums.json').read_text()) != [
            {'file': archive, 'sha256': checksum},
        ]:
            raise ValueError('The archive checksum differs from the package record.')

        extract = root / 'extract'
        with tarfile.open(artifacts / archive) as bundle:
            bundle.extractall(extract, filter='data')
        packaged = extract / 'runtime'
        manifest = json.loads((packaged / 'manifest.json').read_text())
        if (manifest.get('version') != version or manifest.get('checker') != 'checker/workspace.json'
                or manifest.get('compiledChecker') != 'checker/checker.wasm'):
            raise ValueError('The archive does not contain the requested checker SDK.')
        pin_sdk(app, repo, tag, archive, checksum)
        run(app, 'npm', 'ci')
        run(app, sys.executable, 'scripts/build.py', str(packaged))
        run(app, 'node', 'tests/sdk-smoke.cjs')
        run(app, 'npm', 'run', 'test:checker')

        for path, files, message in [
            (sdk, ['Cargo.toml', 'Cargo.lock'], f'Release Rascal Wasm SDK {version}'),
            (app, [str(PAGES), 'docs/GITHUB_PAGES.md'], f'Pin BetterRascal to SDK {version}'),
        ]:
            git(path, 'add', '--', *files)
            git(path, 'diff', '--cached', '--check')
            run(path, 'git', 'commit', '-m', message)
        for file in [archive, 'checksums.json']:
            shutil.copyfile(artifacts / file, state / file)
        return {
            'version': version, 'archive': archive, 'checksum': checksum,
            'runtime_repo': repo, 'ide_repo': repository(ide),
            'runtime_base': runtime_base, 'ide_base': ide_base,
            'runtime_commit': git(sdk, 'rev-parse', 'HEAD'),
            'ide_commit': git(app, 'rev-parse', 'HEAD'),
        }


def publish(runtime, ide, state, plan):
    version, archive = plan['version'], plan['archive']
    tag = f'v{version}'
    repo = plan['runtime_repo']
    main, tagged = remote_refs(runtime, tag)
    app_main, _ = remote_refs(ide)
    target = plan['runtime_commit']
    if (main not in (plan['runtime_base'], target) or tagged not in (None, target)
            or app_main not in (plan['ide_base'], plan['ide_commit'])):
        raise ValueError('A remote branch or release tag differs from the prepared release plan.')
    files = [archive, 'checksums.json']
    expected = {name: 'sha256:' + digest(state / name) for name in files}
    if expected[archive] != 'sha256:' + plan['checksum'] or json.loads(
        (state / 'checksums.json').read_text()
    ) != [{'file': archive, 'sha256': plan['checksum']}]:
        raise ValueError('The saved release artifacts differ from the tested plan.')

    if main != target or tagged is None:
        run(runtime, 'git', 'push', '--atomic', 'origin', f'{target}:{MAIN}',
            f'{target}:refs/tags/{tag}')
    release = get_release(repo, tag)
    if release is None:
        run(runtime, 'gh', 'release', 'create', tag, '--repo', repo, '--verify-tag',
            '--draft', '--title', f'Rascal Wasm SDK {version}',
            '--notes', f'Checker-enabled SDK {version} for BetterRascal.')
        # The release listing can omit a new draft for some seconds.
        for _ in range(10):
            release = get_release(repo, tag)
            if release is not None:
                break
            time.sleep(3)

    def verify_assets(release_info):
        if not release_info or release_info['tag_name'] != tag:
            raise ValueError(f'GitHub did not return release {tag}.')
        assets = {}
        for asset in release_info['assets']:
            name = asset['name']
            if name not in expected or expected[name] != asset.get('digest') or asset['state'] != 'uploaded':
                raise ValueError(f'GitHub asset {name} differs from the tested release.')
            assets[name] = asset
        return assets

    uploaded = verify_assets(release)
    if release['draft']:
        for name in files:
            if name not in uploaded:
                run(runtime, 'gh', 'release', 'upload', tag, str(state / name), '--repo', repo)
        if verify_assets(get_release(repo, tag)).keys() != expected.keys():
            raise ValueError('GitHub did not return both verified release assets.')
        run(runtime, 'gh', 'release', 'edit', tag, '--repo', repo, '--draft=false')
        release = get_release(repo, tag)
    if verify_assets(release).keys() != expected.keys() or release['draft'] or release['prerelease']:
        raise ValueError(f'GitHub did not publish the verified SDK {tag}.')

    if app_main != plan['ide_commit']:
        run(ide, 'git', 'push', 'origin', f'{plan["ide_commit"]}:{MAIN}')
    if remote_refs(ide)[0] != plan['ide_commit']:
        raise ValueError('BetterRascal origin/main does not contain the prepared pin.')
    print(f'Published {release["html_url"]}')
    print(f'Pushed BetterRascal {plan["ide_commit"][:12]} to origin/main.')


def execute(runtime, ide, version, dry_run):
    repo, ide_repo = repository(runtime), repository(ide)
    tag = f'v{version}'
    common = Path(git(runtime, 'rev-parse', '--path-format=absolute', '--git-common-dir'))
    state = common / 'sdk-releases' / tag
    journal = state / 'plan.json'

    def load_plan():
        if not journal.exists():
            return None
        plan = json.loads(journal.read_text())
        if (plan['version'], plan['runtime_repo'], plan['ide_repo']) != (version, repo, ide_repo):
            raise ValueError('The saved release plan belongs to a different repository or version.')
        for path, key in [(runtime, 'runtime_commit'), (ide, 'ide_commit')]:
            git(path, 'cat-file', '-e', plan[key] + '^{commit}')
        return plan

    def inspect():
        plan = load_plan()
        runtime_base, tagged = remote_refs(runtime, tag)
        ide_base, _ = remote_refs(ide)
        if plan:
            if (runtime_base not in (plan['runtime_base'], plan['runtime_commit'])
                    or ide_base not in (plan['ide_base'], plan['ide_commit'])
                    or tagged not in (None, plan['runtime_commit'])):
                raise ValueError('A remote branch or release tag differs from the saved plan.')
            return plan, runtime_base, ide_base, None
        if tagged or get_release(repo, tag):
            raise ValueError(f'{tag} already exists. Resume from the checkout with its release plan.')
        check_checkout(runtime, runtime_base)
        check_checkout(ide, ide_base)
        current = tomllib.loads(git(runtime, 'show', f'{runtime_base}:Cargo.toml'))['package']['version']
        if tuple(map(int, version.split('.'))) <= tuple(map(int, current.split('.'))):
            raise ValueError(f'The new version must be greater than {current}.')
        return None, runtime_base, ide_base, current

    if dry_run:
        plan, runtime_base, ide_base, current = inspect()
        if plan:
            print(f'Would resume {tag} from {journal}.')
        else:
            print(f'Would build and test SDK {current} → {version} from {runtime_base[:12]}.')
        print(f'Would publish {repo} {tag} and update {ide_repo} from {ide_base[:12]}.')
        return

    state.mkdir(parents=True, exist_ok=True)
    with (state.parent / 'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        plan, runtime_base, ide_base, current = inspect()
        if plan is None:
            plan = prepare(runtime, ide, state, repo, version, runtime_base, ide_base, current)
            # Keep both prepared commits reachable across worktree cleanup and Git maintenance.
            git(runtime, 'update-ref', f'refs/sdk-releases/{tag}', plan['runtime_commit'])
            git(ide, 'update-ref', f'refs/sdk-releases/{tag}', plan['ide_commit'])
            pending = journal.with_suffix('.tmp')
            pending.write_text(json.dumps(plan, indent=2) + '\n')
            pending.replace(journal)
        print(f'Release plan: {journal}', flush=True)
        publish(runtime, ide, state, plan)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('version', help='SDK version, for example 0.1.9')
    parser.add_argument('--ide', type=Path, default=ROOT.parent / 'BetterRascal',
                        help='BetterRascal Git checkout')
    parser.add_argument('--dry-run', action='store_true', help='Inspect the plan without changing either repository')
    args = parser.parse_args()
    if not re.fullmatch(r'(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}', args.version):
        parser.error('Supply a version in the form MAJOR.MINOR.PATCH.')
    try:
        execute(ROOT, args.ide.resolve(), args.version, args.dry_run)
    except BlockingIOError:
        parser.exit(1, 'Another SDK release is already running in this checkout.\n')
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        detail = getattr(error, 'stderr', None)
        parser.exit(1, f'{error}\n' + (detail if detail else ''))


if __name__ == '__main__':
    main()
