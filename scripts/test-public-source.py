#!/usr/bin/env python3
"""Self-contained generic export/guard/init safety regressions; no private history.

Full EcoRight layout/link acceptance is tested by test-public-tree.py and enabled
explicitly by --release-contract, never imposed on minimal safety fixtures.
"""
import importlib.util
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest

# Dynamic loading must not dirty a source export before init's forced git add.
sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent.parent


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


guard = load('public_source', 'check-public-source.py')
exporter = load('public_exporter', 'export-public-source.py')
SCRIPTS = ('check-public-source.py', 'export-public-source.py',
           'init-public-repository.py', 'check-public-tree.py', 'project-version.py',
           'test-public-source.py', 'test-public-tree.py')


class PublicSourceTests(unittest.TestCase):
    def command(self, *args, cwd=None, env=None, ok=True):
        result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True)
        if ok:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def commit(self, root):
        self.command('git', 'add', '--all', cwd=root)
        self.command('git', '-c', 'user.name=Release Test', '-c', 'user.email=release@example.invalid',
                     '-c', 'core.hooksPath=/dev/null', '-c', 'commit.gpgsign=false',
                     'commit', '-qm', 'Synthetic public export fixture', cwd=root)

    def fixture(self, base):
        root = base / 'private'
        (root / 'scripts').mkdir(parents=True)
        for name in SCRIPTS:
            shutil.copy2(ROOT / 'scripts' / name, root / 'scripts' / name)
        shutil.copy2(ROOT / '.gitignore', root / '.gitignore')
        (root / '.gitattributes').write_text('/internal export-ignore\n/scripts/archive-snapshot.sh export-ignore\n')
        (root / 'README.md').write_text('Public source\n')
        (root / 'internal').mkdir()
        (root / 'internal/private-release.md').write_text('Synthetic internal history\n')
        (root / 'scripts/archive-snapshot.sh').write_text('#!/bin/sh\n# Internal fixture\n')
        executable = root / 'scripts/public-build.sh'
        executable.write_text('#!/bin/sh\nexit 0\n')
        executable.chmod(0o755)
        self.command('git', 'init', '-q', str(root))
        self.commit(root)
        return root

    def export(self, root, destination, *, ok=True, contract=False):
        return self.command(sys.executable, '-B', str(root / 'scripts/export-public-source.py'),
                            str(destination), *(['--release-contract'] if contract else []), ok=ok)

    def assert_no_residue(self, base, destination):
        self.assertFalse(os.path.lexists(destination))
        self.assertEqual(list(base.glob('.ecoright-public-*')), [])

    def test_private_paths_and_credentials_are_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ['events/2026-01.jsonl', '.env.production', '.git/config',
                         'nested/.credentials/config', 'deploy/macos/data/test.json',
                         'release.jks', 'session/transcript.md', 'test-cases/photo.png',
                         'reports/private-results.json', 'deploy/vps/app/ecoright-api',
                         'deploy/vps/.cache/target/artifact', 'scripts/__pycache__/guard.pyc',
                         'scripts/guard.pyc', '.DS_Store', 'docs/.DS_Store', 'web/._index.html',
                         '__MACOSX/web/index.html', 'downloads/ecoright-latest.apk']:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text('private fixture')
                self.assertTrue(list(guard.issues(root, Path(name))), name)
            source = root / 'source.txt'
            source.write_text('key=' + 'sk-proj-' + 'a' * 40)
            findings = list(guard.issues(root, Path('source.txt')))
            self.assertTrue(findings)
            self.assertNotIn('a' * 40, '\n'.join(findings))

    def test_examples_are_allowed(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / '.env.example').write_text('ADMIN_TOKEN=\nLLM_API_KEY=your-api-key-here\n')
            self.assertEqual(list(guard.issues(root, Path('.env.example'))), [])

    def test_directory_guard_rejects_empty_private_directory_and_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory).resolve()
            root = base / 'source'
            (root / '__pycache__').mkdir(parents=True)
            self.command(sys.executable, '-B', str(ROOT / 'scripts/check-public-source.py'),
                         '--directory', str(root), ok=False)
            (root / '__pycache__').rmdir()
            (root / 'broken').symlink_to(base / 'missing')
            self.command(sys.executable, '-B', str(ROOT / 'scripts/check-public-source.py'),
                         '--directory', str(root), ok=False)

    def test_git_ignores_runtime_and_signing_files_but_keeps_examples(self):
        with tempfile.TemporaryDirectory() as directory:
            self.command('git', 'init', '-q', directory)
            shutil.copy2(ROOT / '.gitignore', Path(directory) / '.gitignore')
            for name in ['events/2026-01.jsonl', '.env.production', 'nested/.env.local',
                         'private.jks', 'private.pem', 'mobile/ecoright-mobile/.credentials/a',
                         'test-cases/photo.png', 'reports/private-results.json',
                         'deploy/vps/app/ecoright-api', 'deploy/vps/.cache/target/artifact',
                         'deploy/vps_docker/data/uploads/photo.jpg', 'deploy/vps_docker/backups/secret.age',
                         'deploy/vps_docker/.state/deploy.lock', 'deploy/vps_docker/.cache/build/artifact']:
                self.command('git', 'check-ignore', '--no-index', name, cwd=directory)
            self.command('git', 'check-ignore', '--no-index', '.env.example', cwd=directory, ok=False)

    def test_export_guard_init_and_reexport_without_private_history(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory).resolve()
            source = self.fixture(base)
            self.assertIn('internal/private-release.md', self.command('git', 'ls-files', cwd=source).stdout)
            (source / '.env').write_text('private local fixture')
            (source / '.DS_Store').write_bytes(b'\x00Finder')
            (source / 'downloads').mkdir()
            (source / 'downloads/ecoright-latest.apk').write_bytes(b'\x00APK')
            (source / 'events').mkdir()
            (source / 'events/private.jsonl').write_text('private event')
            destination = base / 'public'
            self.export(source, destination)
            for name in ('.git', '.env', '.DS_Store', 'downloads/ecoright-latest.apk',
                         'events', 'internal', 'scripts/archive-snapshot.sh'):
                self.assertFalse((destination / name).exists(), name)
            self.assertEqual((destination / 'README.md').read_text(), 'Public source\n')
            self.assertEqual((destination / 'scripts/public-build.sh').stat().st_mode & 0o777, 0o755)
            self.command(sys.executable, '-B', str(destination / 'scripts/check-public-source.py'),
                         '--directory', str(destination))
            env = dict(os.environ, GIT_AUTHOR_NAME='Ambient Identity',
                       GIT_AUTHOR_EMAIL='ambient@example.invalid', GIT_COMMITTER_NAME='Ambient Identity',
                       GIT_COMMITTER_EMAIL='ambient@example.invalid')
            self.command(sys.executable, '-B', str(destination / 'scripts/init-public-repository.py'),
                         str(destination), env=env)
            self.assertEqual(self.command('git', 'rev-list', '--count', 'HEAD', cwd=destination).stdout.strip(), '1')
            self.assertEqual(len(self.command('git', 'rev-list', '--parents', '-n', '1', 'HEAD',
                                             cwd=destination).stdout.split()), 1)
            metadata = self.command('git', 'show', '-s', '--format=%an <%ae>%n%cn <%ce>%n%B',
                                    'HEAD', cwd=destination).stdout
            self.assertEqual(metadata.splitlines()[:2], [
                'Hossen <hossen.cai@gmail.com>', 'Hossen <hossen.cai@gmail.com>'])
            self.assertIn('Signed-off-by: Hossen <hossen.cai@gmail.com>', metadata)
            for args, expected in [(('branch', '--format=%(refname:short)'), 'main'),
                                   (('tag', '--list'), ''), (('remote',), ''),
                                   (('status', '--porcelain'), ''),
                                   (('config', '--local', '--get', 'user.name'), 'Hossen'),
                                   (('config', '--local', '--get', 'user.email'), 'hossen.cai@gmail.com')]:
                self.assertEqual(self.command('git', *args, cwd=destination).stdout.strip(), expected)
            self.command(sys.executable, '-B', str(destination / 'scripts/init-public-repository.py'),
                         str(destination), ok=False)
            # Future public development is not constrained to one commit.
            (destination / 'README.md').write_text('Public follow-up\n')
            self.commit(destination)
            again = base / 'public-again'
            self.export(destination, again)
            self.assertEqual((again / 'README.md').read_text(), 'Public follow-up\n')
            for name in SCRIPTS:
                self.assertTrue((again / 'scripts' / name).is_file(), name)
            for root in (source, destination, again):
                self.assertEqual(list(root.rglob('__pycache__')), [])
            # The tests have no dependency on the original private repository.
            self.command(sys.executable, '-B', str(again / 'scripts/test-public-tree.py'))

    def test_export_refuses_existing_dirty_or_symlink_destination_without_residue(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory).resolve()
            source = self.fixture(base)
            destination = base / 'existing'
            destination.mkdir()
            (destination / 'keep').write_text('unchanged')
            self.export(source, destination, ok=False)
            self.assertEqual((destination / 'keep').read_text(), 'unchanged')
            link = base / 'broken-destination'
            link.symlink_to(base / 'missing')
            self.export(source, link, ok=False)
            self.assertTrue(link.is_symlink())
            parent = base / 'parent-link'
            parent.symlink_to(base, target_is_directory=True)
            self.export(source, parent / 'output', ok=False)
            self.assert_no_residue(base, base / 'output')
            self.export(source, source / 'nested-output', ok=False)
            self.assert_no_residue(base, source / 'nested-output')
            self.export(source, base / 'absent-parent/output', ok=False)
            (source / 'README.md').write_text('Uncommitted changes')
            self.export(source, base / 'dirty', ok=False)
            self.assert_no_residue(base, base / 'dirty')
            self.command('git', 'add', 'README.md', cwd=source)
            self.export(source, base / 'staged-dirty', ok=False)
            self.assert_no_residue(base, base / 'staged-dirty')
            self.command('git', 'restore', '--staged', '--worktree', 'README.md', cwd=source)
            (source / 'untracked.txt').write_text('untracked')
            self.export(source, base / 'untracked', ok=False)
            self.assert_no_residue(base, base / 'untracked')

    def test_export_rejects_tracked_symlink_or_credentials_without_residue(self):
        for kind in ('symlink', 'credential'):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as directory:
                base = Path(directory).resolve()
                source = self.fixture(base)
                if kind == 'symlink':
                    (source / 'unsafe-link').symlink_to('/outside-fixture')
                else:
                    (source / 'unsafe.txt').write_text('key=' + 'sk-proj-' + 'a' * 40)
                self.commit(source)
                self.export(source, base / 'failed', ok=False)
                self.assert_no_residue(base, base / 'failed')

    def test_default_tracked_guard_still_scans_export_ignored_credentials(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory).resolve()
            source = self.fixture(base)
            (source / 'internal/private-release.md').write_text('key=' + 'sk-proj-' + 'a' * 40)
            self.commit(source)
            result = self.command(sys.executable, '-B', str(source / 'scripts/check-public-source.py'), ok=False)
            self.assertIn('provider credential', result.stderr)
            self.assertNotIn('a' * 40, result.stderr)
            self.export(source, base / 'filtered')

    def test_unsafe_archive_entries_are_rejected(self):
        for name, kind in [('../escape', tarfile.REGTYPE), ('/absolute', tarfile.REGTYPE),
                           ('link', tarfile.SYMTYPE), ('hardlink', tarfile.LNKTYPE),
                           ('pipe', tarfile.FIFOTYPE), ('device', tarfile.CHRTYPE)]:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as directory:
                base = Path(directory)
                archive = base / 'unsafe.tar'
                with tarfile.open(archive, 'w') as tar:
                    member = tarfile.TarInfo(name)
                    member.type = kind
                    member.linkname = '../escape'
                    tar.addfile(member, io.BytesIO())
                staging = base / 'staging'
                staging.mkdir()
                with self.assertRaises(ValueError):
                    exporter.extract_archive(archive, staging)
                self.assertEqual(list(staging.iterdir()), [])

    def test_release_contract_is_explicit_for_generic_fixtures(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory).resolve()
            source = self.fixture(base)
            self.export(source, base / 'generic')
            self.export(source, base / 'release', contract=True, ok=False)
            self.assert_no_residue(base, base / 'release')
            self.command(sys.executable, '-B', str(ROOT / 'scripts/init-public-repository.py'),
                         str(base / 'generic'), '--release-contract', ok=False)
            self.assertFalse((base / 'generic/.git').exists())

    def test_initializer_refuses_symlink_or_contaminated_export_before_git_init(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory).resolve()
            source = self.fixture(base)
            destination = base / 'public'
            self.export(source, destination)
            link = base / 'alias'
            link.symlink_to(destination, target_is_directory=True)
            initializer = str(ROOT / 'scripts/init-public-repository.py')
            self.command(sys.executable, '-B', initializer, str(link), ok=False)
            (destination / '__pycache__').mkdir()
            self.command(sys.executable, '-B', initializer, str(destination), ok=False)
            self.assertFalse((destination / '.git').exists())
            (destination / '__pycache__').rmdir()
            metadata = destination / 'scripts/.DS_Store'
            metadata.write_bytes(b'\x00Finder')
            result = self.command(sys.executable, '-B', initializer, str(destination), ok=False)
            self.assertIn('scripts/.DS_Store', result.stderr)
            self.assertFalse((destination / '.git').exists())
            metadata.unlink()
            external = base / 'outside-guard.py'
            marker = base / 'must-not-execute'
            external.write_text(f'from pathlib import Path\nPath({str(marker)!r}).touch()\n')
            (destination / 'scripts/check-public-source.py').unlink()
            (destination / 'scripts/check-public-source.py').symlink_to(external)
            self.command(sys.executable, '-B', initializer, str(destination), ok=False)
            self.assertFalse(marker.exists())
            self.assertFalse((destination / '.git').exists())


if __name__ == '__main__':
    unittest.main()
