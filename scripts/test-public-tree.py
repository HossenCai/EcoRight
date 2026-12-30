#!/usr/bin/env python3
"""EcoRight release-contract tests using synthetic trees, never private files/tags."""
import importlib.util
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location('public_tree', ROOT / 'scripts/check-public-tree.py')
contract = importlib.util.module_from_spec(spec)
spec.loader.exec_module(contract)


class PublicTreeTests(unittest.TestCase):
    def fixture(self, directory, version='0.1.0'):
        root = Path(directory).resolve() / 'release'
        for name in contract.REQUIRED:
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text('Public input\n', encoding='utf-8')
        (root / 'Cargo.toml').write_text(f'[workspace.package]\nversion = "{version}"\n')
        for name in ('README.md', 'VPS_UPGRADE.md'):
            path = root / 'docs/release' / f'v{version}' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text('# Release\n')
        (root / 'README.md').write_text(
            '# Public source\n[Build](docs/BUILD.md#build)\n'
            '[release][notes]\n[notes]: docs/release/v' + version + '/README.md\n')
        (root / 'docs/BUILD.md').write_text('# Build\n[Home](../README.md#public-source)\n')
        return root

    def test_complete_public_tree_and_relative_links(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self.fixture(directory)
            self.assertEqual(list(contract.issues(root)), [])
            result = subprocess.run([sys.executable, '-B', str(ROOT / 'scripts/check-public-tree.py'),
                                     '--directory', str(root)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(list(root.rglob('__pycache__')), [])

    def test_future_release_uses_authoritative_version_not_fixed_initial_version(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self.fixture(directory, '2.7.3')
            self.assertEqual(list(contract.issues(root)), [])
            shutil.rmtree(root / 'docs/release/v2.7.3')
            findings = '\n'.join(contract.issues(root))
            self.assertIn('v2.7.3/README.md', findings)
            self.assertIn('v2.7.3/VPS_UPGRADE.md', findings)
            self.assertNotIn('v0.1.0', findings)

    def test_real_future_public_one_x_releases_are_allowed(self):
        for version in ('1.0.0', '1.5.0', '1.6.0'):
            with self.subTest(version=version), tempfile.TemporaryDirectory() as directory:
                root = self.fixture(directory, version)
                record = root / 'docs/release/v1.0.0/README.md'
                record.parent.mkdir(parents=True, exist_ok=True)
                record.write_text('# First stable public release\n')
                with (root / 'README.md').open('a') as output:
                    output.write('[Public 1.x](docs/release/v1.0.0/README.md)\n'
                                 '[Public tag](https://github.com/HossenCai/EcoRight/releases/tag/v1.0.0)\n')
                    if version != '1.0.0':
                        output.write('[Current](https://github.com/HossenCai/EcoRight/releases/tag/v' + version + ')\n')
                self.assertEqual(list(contract.issues(root)), [])

    def test_old_tag_requires_both_reached_version_and_public_release_record(self):
        for version, record in [('0.1.0', True), ('1.6.0', False), ('1.5.0-rc.1', True)]:
            with self.subTest(version=version, record=record), tempfile.TemporaryDirectory() as directory:
                root = self.fixture(directory, version)
                if record:
                    path = root / 'docs/release/v1.5.0/README.md'
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text('# Synthetic release record\n')
                (root / 'docs/BUILD.md').write_text(
                    '# Build\n[Old tag](https://github.com/HossenCai/EcoRight/releases/tag/v1.5.0)\n')
                self.assertIn('retired private', '\n'.join(contract.issues(root)))

    def test_required_source_licenses_build_and_release_inputs(self):
        for name in ('.github/workflows/ci.yml', '.github/pull_request_template.md',
                     '.github/ISSUE_TEMPLATE/config.yml', '.github/ISSUE_TEMPLATE/bug_report.yml',
                     '.github/ISSUE_TEMPLATE/feature_request.yml',
                     'crates/ecoright-api/src/main.rs', 'LICENSE-MIT', 'LICENSE-CONTENT',
                     'scripts/build-public.sh', 'scripts/check-public-tree.py', 'docs/BUILD.md',
                     'docs/assets/screenshots/ecoright-mobile-result.jpg',
                     'docs/assets/screenshots/ecoright-web-result.jpg',
                     'docs/release/v0.1.0/VPS_UPGRADE.md'):
            with self.subTest(name=name), tempfile.TemporaryDirectory() as directory:
                root = self.fixture(directory)
                (root / name).unlink()
                self.assertTrue(any(name in finding for finding in contract.issues(root)))

    def test_internal_material_is_rejected_even_without_private_history(self):
        for name in ('internal/old.md', 'openspec/archive/design.md', 'docs/DESIGN.md',
                     'docs/OPEN_SOURCE_REMEDIATION.md', 'mobile/CHANGELOG.md',
                     'docs/release/v1.5.0/README.md', 'scripts/archive-snapshot.sh'):
            with self.subTest(name=name), tempfile.TemporaryDirectory() as directory:
                root = self.fixture(directory)
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text('Synthetic internal material\n')
                self.assertTrue(any('internal/retired material in public tree' in finding
                                    for finding in contract.issues(root)))

    def test_missing_internal_escaping_and_old_tag_links_fail(self):
        for link in ('missing.md', '../internal/private.md', '../docs/OPEN_SOURCE_REMEDIATION.md',
                     '../docs/release/v1.5.0/README.md', '../../outside.md',
                     'https://github.com/HossenCai/EcoRight/releases/tag/v1.5.0',
                     'https://github.com/HossenCai/EcoRight/tree/v1.2.0',
                     'https://github.com/HossenCai/EcoRight/blob/main/internal/old.md',
                     'https://github.com/HossenCai/EcoRight/blob/main/docs/DESIGN.md',
                     'https://raw.githubusercontent.com/HossenCai/EcoRight/v1.5.0/README.md'):
            with self.subTest(link=link), tempfile.TemporaryDirectory() as directory:
                root = self.fixture(directory)
                (root / 'docs/BUILD.md').write_text(f'# Build\n[bad]({link})\n')
                self.assertTrue(list(contract.document_issues(root, Path('docs/BUILD.md'))))

    def test_inline_reference_html_percent_encoding_and_anchors(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self.fixture(directory)
            (root / 'docs/file name.md').write_text('# Heading\n# Heading\n<a id="custom"></a>\n')
            (root / 'docs/BUILD.md').write_text(
                '# Build\n[x](file%20name.md#heading-1)\n[x][ref]\n'
                '[ref]: <file name.md#custom>\n<a href="../README.md#public-source">Home</a>\n')
            self.assertEqual(list(contract.issues(root)), [])
            (root / 'docs/BUILD.md').write_text('# Build\n[x](file%20name.md#absent)\n')
            self.assertIn('missing document anchor', '\n'.join(contract.issues(root)))
            (root / 'docs/BUILD.md').write_text('# Build\n[x][missing]\n')
            self.assertIn('undefined Markdown link reference', '\n'.join(contract.issues(root)))
            (root / 'docs/BUILD.md').write_text('# Build\n<a href="missing.md">Broken</a>\n')
            self.assertIn('broken relative document link', '\n'.join(contract.issues(root)))

    def test_dependencies_schema_fixtures_and_future_tags_are_not_blanket_banned(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self.fixture(directory)
            (root / 'Cargo.lock').write_text('version = "1.5.0"\n')
            (root / 'schema.json').write_text('{"version": "1.3.0"}\n')
            (root / 'test-fixture.json').write_text('{"app_version": "1.2.0"}\n')
            (root / 'docs/BUILD.md').write_text(
                '# Build\nToolchain 1.5.0; schema 1.2.0.\n'
                '[Dependency](https://github.com/other/project/releases/tag/v1.5.0)\n'
                '[Future public release](https://github.com/HossenCai/EcoRight/releases/tag/v2.0.0)\n'
                '```md\n[Example only](nonexistent-template.md)\n```\n')
            self.assertEqual(list(contract.issues(root)), [])

    def test_symlink_required_file_is_not_accepted(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self.fixture(directory)
            (root / 'LICENSE-MIT').unlink()
            (root / 'LICENSE-MIT').symlink_to('LICENSE-APACHE')
            self.assertIn('symlink', '\n'.join(contract.issues(root)))

    def test_generic_export_release_contract_and_reexport(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self.fixture(directory)
            # Use the actual shipped scripts, not fixture placeholders.
            for name in ('check-public-source.py', 'check-public-tree.py', 'export-public-source.py',
                         'init-public-repository.py', 'test-public-source.py', 'test-public-tree.py',
                         'project-version.py'):
                shutil.copy2(ROOT / 'scripts' / name, root / 'scripts' / name)
            # Minimal version fields for the real staged project-version.py check.
            (root / 'Cargo.lock').write_text('[[package]]\nname = "ecoright-api"\nversion = "0.1.0"\n'
                                             '[[package]]\nname = "ecoright-eval"\nversion = "0.1.0"\n')
            mobile = root / 'mobile/ecoright-mobile'
            (mobile / 'app.json').write_text('{"expo":{"version":"0.1.0","android":{"versionCode":5}}}')
            (mobile / 'package.json').write_text('{"version":"0.1.0"}')
            (mobile / 'package-lock.json').write_text('{"version":"0.1.0","packages":{"":{"version":"0.1.0"}}}')
            (root / 'web/assets/app.js').write_text("const VERSION = '0.1.0';\n")
            (root / 'web/index.html').write_text('<span id="appVersion">0.1.0</span>')
            (root / 'web/site/index.html').write_text('<meta name="ecoright-version" content="0.1.0">'
                                                       '<span data-source-version>0.1.0</span>')
            (root / 'web/site/assets/releases.json').write_text('{"version":"0.1.0","android":null,"ios":null}')
            (root / 'README.md').write_text('# Public source\nVersion: v0.1.0\n')
            (root / '.gitattributes').write_text('/internal export-ignore\n')
            (root / 'internal').mkdir()
            (root / 'internal/fixture.md').write_text('Synthetic private release archive\n')
            commands = [
                ['git', 'init', '-q', str(root)],
                ['git', '-C', str(root), 'add', '.'],
                ['git', '-C', str(root), '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
                 '-c', 'core.hooksPath=/dev/null', '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Fixture'],
            ]
            for command in commands:
                result = subprocess.run(command, capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
            public = Path(directory).resolve() / 'public'
            result = subprocess.run([sys.executable, '-B', str(root / 'scripts/export-public-source.py'),
                                     str(public), '--release-contract'], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertFalse((public / 'internal').exists())
            result = subprocess.run([sys.executable, '-B', str(public / 'scripts/init-public-repository.py'),
                                     str(public), '--release-contract'], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            again = Path(directory).resolve() / 'again'
            result = subprocess.run([sys.executable, '-B', str(public / 'scripts/export-public-source.py'),
                                     str(again), '--release-contract'], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(list(contract.issues(again)), [])
            self.assertEqual(list(again.rglob('__pycache__')), [])
            self.assertTrue((again / '.github/workflows/ci.yml').is_file())

            # Simulate archive-only omissions and a committed version mismatch.
            for change, expected in (('/.github export-ignore\n', '.github/workflows/ci.yml'),
                                     ('', 'version drift')):
                with self.subTest(expected=expected):
                    (root / '.gitattributes').write_text('/internal export-ignore\n' + change)
                    if not change:
                        (mobile / 'package.json').write_text('{"version":"0.2.0"}')
                    for command in commands[1:]:
                        subprocess.run(command, check=True)
                    failed = Path(directory).resolve() / 'failed'
                    result = subprocess.run([sys.executable, '-B', str(root / 'scripts/export-public-source.py'),
                                             str(failed), '--release-contract'], capture_output=True, text=True)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(expected, result.stderr)
                    self.assertFalse(failed.exists())


if __name__ == '__main__':
    unittest.main()
