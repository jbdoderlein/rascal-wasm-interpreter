"""Check release recovery without GitHub writes."""
import copy
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts/release-sdk.py'
SPEC = importlib.util.spec_from_file_location('release_sdk', SCRIPT)
sdk = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(sdk)


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.state = Path(temporary.name)
        self.runtime, self.ide = self.state / 'runtime', self.state / 'ide'
        self.archive = 'rascal-wasm-runtime-0.1.9.tar.gz'
        (self.state / self.archive).write_bytes(b'tested archive')
        checksum = sdk.digest(self.state / self.archive)
        (self.state / 'checksums.json').write_text(json.dumps([
            {'file': self.archive, 'sha256': checksum},
        ]))
        self.plan = {
            'version': '0.1.9', 'archive': self.archive, 'checksum': checksum,
            'runtime_repo': 'example/runtime', 'runtime_base': 'sdk-old', 'runtime_commit': 'sdk-new',
            'ide_base': 'ide-old', 'ide_commit': 'ide-new',
        }
        self.heads = {self.runtime: ('sdk-old', None), self.ide: ('ide-old', None)}
        self.release = None
        self.commands = []
        self.failure = None

    def fake_run(self, directory, *args):
        self.commands.append((directory, *args))
        if self.failure and self.failure(directory, args):
            raise subprocess.CalledProcessError(1, args)
        if args[:2] == ('git', 'push'):
            if directory == self.runtime:
                self.heads[directory] = ('sdk-new', 'sdk-new')
            else:
                self.heads[directory] = ('ide-new', None)
        elif args[:3] == ('gh', 'release', 'create'):
            self.release = {
                'tag_name': 'v0.1.9', 'draft': True, 'prerelease': False, 'assets': [],
                'html_url': 'https://github.com/example/runtime/releases/tag/v0.1.9',
            }
        elif args[:3] == ('gh', 'release', 'upload'):
            path = Path(args[4])
            self.release['assets'].append({
                'name': path.name, 'digest': f'sha256:{sdk.digest(path)}', 'state': 'uploaded',
            })
        elif args[:3] == ('gh', 'release', 'edit'):
            self.release['draft'] = False
        else:
            self.fail(f'Unexpected command {args}')

    def publish(self):
        with patch.object(sdk, 'remote_refs', side_effect=lambda path, tag=None: self.heads[path]), \
             patch.object(sdk, 'get_release', side_effect=lambda *_: copy.deepcopy(self.release)), \
             patch.object(sdk, 'run', side_effect=self.fake_run):
            sdk.publish(self.runtime, self.ide, self.state, self.plan)

    def test_resume_partial_upload_and_failed_ide_push(self):
        self.failure = lambda _, args: args[:3] == ('gh', 'release', 'upload') and args[4].endswith('checksums.json')
        with self.assertRaises(subprocess.CalledProcessError):
            self.publish()
        self.assertTrue(self.release['draft'])
        self.assertEqual([asset['name'] for asset in self.release['assets']], [self.archive])
        self.assertEqual(self.heads[self.ide][0], 'ide-old')

        self.failure = lambda directory, _: directory == self.ide
        self.commands.clear()
        with self.assertRaises(subprocess.CalledProcessError):
            self.publish()
        self.assertEqual([command[3] for command in self.commands[:-1]], ['upload', 'edit'])
        self.assertFalse(self.release['draft'])
        self.assertEqual(self.heads[self.ide][0], 'ide-old')

        self.failure = None
        self.commands.clear()
        self.publish()
        self.assertEqual(len(self.commands), 1)
        self.assertEqual(self.heads[self.ide][0], 'ide-new')
        self.commands.clear()
        self.publish()
        self.assertEqual(self.commands, [])

    def test_reject_remote_branch_drift(self):
        self.heads[self.ide] = ('other-commit', None)
        with self.assertRaisesRegex(ValueError, 'differs from the prepared release plan'):
            self.publish()
        self.assertEqual(self.commands, [])

    def test_reject_asset_checksum_mismatch(self):
        self.heads[self.runtime] = ('sdk-new', 'sdk-new')
        self.release = {
            'tag_name': 'v0.1.9', 'draft': True,
            'assets': [{'name': self.archive, 'digest': 'sha256:wrong', 'state': 'uploaded'}],
        }
        with self.assertRaisesRegex(ValueError, 'differs from the tested release'):
            self.publish()
        self.assertEqual(self.commands, [])
