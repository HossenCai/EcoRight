#!/usr/bin/env python3
"""Isolated cleanup tests; Docker calls are mocked, deletion only in TemporaryDirectory."""
import contextlib
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parent.parent / 'deploy/vps_docker/cleanup.sh'
PYTHON = SCRIPT.read_text().split("<<'PY'\n", 1)[1].rsplit('\nPY', 1)[0]
# Load the actual embedded implementation without its CLI entry point.
IMPLEMENTATION = PYTHON.split('\ntry:\n    main()', 1)[0]


class CleanupTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.deploy = self.root / 'deploy/vps_docker'
        self.deploy.mkdir(parents=True)
        (self.root / '.git').mkdir()
        for name in ('.env', '.api.env', 'compose.yml'):
            (self.deploy / name).write_text('private configuration')
        for name in ('data', 'downloads', 'backups'):
            (self.deploy / name).mkdir()
            (self.deploy / name / 'keep').write_text('important')
        (self.root / 'web').mkdir()
        (self.root / 'web/index.html').write_text('tracked source')
        (self.root / 'web/private.env').write_text('untracked private data')
        self.calls = []
        self.modified = False
        self.mounts = []
        self.git_files = ['web/index.html']

    def load(self, *args):
        namespace = {'__name__': 'cleanup_test'}
        with patch.object(sys, 'argv', ['-', str(self.deploy), *args]):
            exec(compile(IMPLEMENTATION, str(SCRIPT), 'exec'), namespace)
        namespace['run'] = self.run_mock
        return namespace

    def run_mock(self, command):
        import json
        self.calls.append(command)
        if command[0] == 'git':
            if 'rev-parse' in command:
                return str(self.root) + '\n'
            if 'status' in command:
                return ' M web/index.html\n' if self.modified else ''
            if 'ls-files' in command:
                return '\0'.join(self.git_files) + '\0'
        if command[:3] == ['docker', 'ps', '-aq']:
            return 'running stopped other\n'
        if command[:2] == ['docker', 'inspect']:
            return json.dumps([
                {'Id': 'running', 'Name': '/api', 'Image': 'sha256:running',
                 'Mounts': [{'Type': 'bind', 'Source': str(p)} for p in self.mounts],
                 'State': {'Status': 'running'}, 'Config': {'Labels': {}}},
                {'Id': 'stopped', 'Name': '/old-api', 'Image': 'sha256:stopped',
                 'State': {'Status': 'exited'}, 'Config': {'Labels': {
                     'com.docker.compose.project': 'ecoright-vps-docker',
                     'com.docker.compose.project.working_dir': str(self.deploy)}}},
                {'Id': 'other', 'Name': '/other', 'Image': 'sha256:other',
                 'State': {'Status': 'exited'}, 'Config': {'Labels': {}}},
            ])
        if command[:3] == ['docker', 'image', 'inspect']:
            return json.dumps([{'Id': 'sha256:current'}])
        if command[:3] == ['docker', 'image', 'ls']:
            return '\n'.join(json.dumps({'Repository': command[-1], 'Tag': tag, 'ID': iid})
                             for tag, iid in [('v1', 'sha256:current'), ('alias', 'sha256:current'),
                                              ('rollback', 'sha256:rollback'), ('rollback-alias', 'sha256:rollback'),
                                              ('running', 'sha256:running'), ('stopped', 'sha256:stopped'),
                                              ('other', 'sha256:other'), ('obsolete', 'sha256:obsolete')])
        if command[:2] == ['docker', 'compose']:
            return json.dumps({'name': 'ecoright-vps-docker', 'services': {
                s: {'image': s + ':v1'} for s in ('api', 'web', 'cloudflared')}})
        if command[:3] in (['docker', 'container', 'rm'], ['docker', 'image', 'rm']):
            return ''
        raise AssertionError('unexpected command: ' + repr(command))

    def execute(self, *args):
        namespace = self.load(*args)
        with patch('os.geteuid', return_value=0), contextlib.redirect_stdout(io.StringIO()):
            namespace['main']()
        return namespace

    def deletions(self):
        return [c for c in self.calls if c[:3] in (['docker', 'container', 'rm'], ['docker', 'image', 'rm'])]

    def test_report_has_no_side_effects(self):
        before = sorted(str(p) for p in self.root.rglob('*'))
        self.execute('--remove-source', '--remove-old-images', '--remove-stopped-containers')
        self.assertEqual([], self.deletions())
        self.assertEqual(before, sorted(str(p) for p in self.root.rglob('*')))
        self.assertTrue((self.root / 'web/index.html').exists())

    def test_yes_alone_does_not_apply(self):
        self.execute('--yes', '--remove-source', '--remove-old-images')
        self.assertTrue((self.root / 'web/index.html').exists())
        self.assertEqual([], self.deletions())

    def test_report_overrides_apply(self):
        self.execute('--apply', '--report', '--yes', '--remove-source')
        self.assertTrue((self.root / 'web/index.html').exists())

    def test_only_obsolete_image_tags_are_removed(self):
        self.execute('--apply', '--yes', '--remove-old-images', '--remove-stopped-containers')
        self.assertEqual([
            ['docker', 'container', 'rm', 'stopped'],
            ['docker', 'image', 'rm', 'ecoright-vps-docker-api:obsolete'],
            ['docker', 'image', 'rm', 'ecoright-vps-docker-web:obsolete'],
        ], self.deletions())

    def confirm_via_pty(self, answer):
        import builtins
        import os
        import pty
        master, slave = pty.openpty()
        original_open = builtins.open

        def open_terminal(path, *args, **kwargs):
            if path == '/dev/tty':
                # Linux's buffered read/write open rejects non-seekable TTYs;
                # emulate that restriction on platforms where r+ happens to work.
                mode = args[0] if args else kwargs.get('mode', 'r')
                if '+' in mode:
                    raise io.UnsupportedOperation('File or stream is not seekable.')
                path = os.ttyname(slave)
            return original_open(path, *args, **kwargs)

        try:
            os.write(master, (answer + '\n').encode())
            with patch('builtins.open', side_effect=open_terminal):
                self.execute('--apply', '--remove-old-images')
        finally:
            os.close(master)
            os.close(slave)

    def test_real_terminal_confirmation_accepts_delete(self):
        self.confirm_via_pty('DELETE')
        self.assertEqual(2, len(self.deletions()))

    def test_real_terminal_wrong_confirmation_blocks_deletion(self):
        with self.assertRaisesRegex(RuntimeError, '确认不匹配'):
            self.confirm_via_pty('NO')
        self.assertEqual([], self.deletions())

    def test_missing_terminal_blocks_deletion(self):
        with patch('builtins.open', side_effect=OSError('no controlling terminal')):
            with self.assertRaisesRegex(RuntimeError, '无法读取交互终端'):
                self.execute('--apply', '--remove-old-images')
        self.assertEqual([], self.deletions())

    def test_source_deletion_keeps_untracked_data_and_deploy(self):
        self.execute('--apply', '--yes', '--remove-source')
        self.assertFalse((self.root / 'web/index.html').exists())
        self.assertTrue((self.root / 'web/private.env').exists())
        for directory in ('data', 'downloads', 'backups'):
            self.assertTrue((self.deploy / directory / 'keep').exists())
        self.assertTrue((self.deploy / '.api.env').exists())

    def test_checkout_extras_deletes_everything_except_deployment(self):
        (self.root / 'docs').mkdir()
        (self.root / 'docs/README.md').write_text('documentation')
        (self.root / 'deploy/vps').mkdir()
        (self.root / 'deploy/vps/config').write_text('old deployment')
        self.execute('--apply', '--yes', '--remove-checkout-extras')
        self.assertFalse((self.root / '.git').exists())
        self.assertFalse((self.root / 'web').exists())
        self.assertFalse((self.root / 'docs').exists())
        self.assertFalse((self.root / 'deploy/vps').exists())
        self.assertTrue((self.deploy / '.api.env').exists())
        self.assertTrue((self.deploy / 'data/keep').exists())
        self.assertTrue((self.deploy / 'downloads/keep').exists())
        self.assertTrue((self.deploy / 'backups/keep').exists())
        self.assertEqual([], self.deletions())

    def test_checkout_extras_refuses_container_bind_mount(self):
        (self.root / 'docs').mkdir()
        (self.root / 'docs/README.md').write_text('documentation')
        self.mounts = [self.root / 'docs']
        with self.assertRaisesRegex(RuntimeError, '绑定挂载'):
            self.execute('--apply', '--yes', '--remove-checkout-extras')
        self.assertTrue((self.root / 'docs/README.md').exists())

    def test_checkout_extras_refuses_symlinks(self):
        (self.root / 'external').mkdir()
        (self.root / 'external/keep').write_text('external')
        (self.root / 'docs-link').symlink_to(self.root / 'external', target_is_directory=True)
        with self.assertRaisesRegex(RuntimeError, '符号链接'):
            self.execute('--apply', '--yes', '--remove-checkout-extras')
        self.assertTrue((self.root / 'external/keep').exists())

    def test_missing_git_metadata_blocks_source_cleanup(self):
        import shutil
        shutil.rmtree(self.root / '.git')
        with self.assertRaisesRegex(RuntimeError, '找不到仓库的 .git 元数据'):
            self.execute('--remove-source')
        self.assertTrue((self.root / 'web/index.html').exists())

    def test_modified_source_blocks_all_deletions(self):
        self.modified = True
        with self.assertRaisesRegex(RuntimeError, 'Git 修改'):
            self.execute('--apply', '--yes', '--remove-source', '--remove-old-images')
        self.assertEqual([], self.deletions())

    def test_bind_mount_blocks_source_deletion(self):
        self.mounts = [self.root / 'web']
        with self.assertRaisesRegex(RuntimeError, '绑定挂载'):
            self.execute('--apply', '--yes', '--remove-source')
        self.assertTrue((self.root / 'web/index.html').exists())

    def test_deployment_lock_blocks_cleanup(self):
        import fcntl
        (self.deploy / '.state').mkdir()
        with (self.deploy / '.state/deploy.lock').open('a') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            with self.assertRaisesRegex(RuntimeError, '操作运行中'):
                self.execute('--apply', '--yes', '--remove-old-images')
        self.assertEqual([], self.deletions())

    def test_symlink_ancestor_blocks_source_deletion(self):
        elsewhere = self.root / 'elsewhere'
        (self.root / 'web').rename(elsewhere)
        (self.root / 'web').symlink_to(elsewhere, target_is_directory=True)
        with self.assertRaisesRegex(RuntimeError, '符号链接'):
            self.execute('--apply', '--yes', '--remove-source')
        self.assertTrue((elsewhere / 'index.html').exists())


if __name__ == '__main__':
    unittest.main()
