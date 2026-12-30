#!/usr/bin/env python3
"""Self-contained version/build regressions; no dependencies or native builds."""
import ast
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / 'scripts/project-version.py'
spec = importlib.util.spec_from_file_location('project_version', SCRIPT)
version_tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(version_tool)


class VersionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        files = {
            'Cargo.toml': '[workspace.package]\nversion = "0.1.0"\nedition = "2021"\n[workspace.dependencies]\nother = "1.5.0"\n',
            'Cargo.lock': 'version = 4\n\n[[package]]\nname = "ecoright-api"\nversion = "0.1.0"\n\n[[package]]\nname = "ecoright-eval"\nversion = "0.1.0"\n\n[[package]]\nname = "dependency"\nversion = "0.1.0"\n',
            'mobile/ecoright-mobile/app.json': json.dumps({'expo': {'version': '0.1.0', 'android': {'versionCode': 5}, 'ios': {'buildNumber': '97'}}}),
            'mobile/ecoright-mobile/package.json': json.dumps({'version': '0.1.0', 'dependencies': {'third-party': '0.1.0'}}),
            'mobile/ecoright-mobile/package-lock.json': json.dumps({'version': '0.1.0', 'packages': {'': {'version': '0.1.0'}, 'node_modules/third-party': {'version': '0.1.0', 'integrity': 'unchanged'}}}),
            'mobile/ecoright-mobile/eas.json': '{"cli":{"appVersionSource":"remote"},"build":{"production":{"autoIncrement":true}}}',
            'web/assets/app.js': "  const VERSION = '0.1.0';\nconst SCHEMA_VERSION = '0.1.0';\n",
            'web/index.html': '<span id="appVersion">0.1.0</span><p>0.1.0</p>',
            'web/site/index.html': '<meta name="ecoright-version" content="0.1.0">\n<span data-source-version>0.1.0</span>\n<a href="/0.1.0.apk">old</a>',
            'web/site/assets/releases.json': json.dumps({'version': '0.1.0', 'android': None, 'ios': None}),
            'README.md': '# Project\nVersion: v0.1.0\n\nDependency 0.1.0 unchanged.\n',
        }
        for path, content in files.items():
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content, encoding='utf-8')

    def command(self, *args, ok=True):
        result = subprocess.run([sys.executable, '-B', str(SCRIPT), '--root', str(self.root), *args], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0 if ok else 1, result.stdout + result.stderr)
        return result

    def snapshot(self):
        return {str(p.relative_to(self.root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in self.root.rglob('*') if p.is_file()}

    def data(self, path):
        return json.loads((self.root / path).read_text(encoding='utf-8'))

    def test_consistent_check_and_get_are_strictly_read_only(self):
        before = self.snapshot()
        self.command('check')
        self.assertEqual(self.command('get').stdout.strip(), '0.1.0')
        self.assertEqual(self.command('get', '--field', 'android-code').stdout.strip(), '5')
        self.assertEqual(before, self.snapshot())
        self.assertFalse((self.root / 'mobile/ecoright-mobile/android').exists())

    def test_all_declared_version_fields_detect_drift_without_writes(self):
        baseline = self.snapshot()
        for path, original, _, _ in version_tool.targets(self.root, '0.1.0', 5):
            if path == 'Cargo.toml':
                continue
            with self.subTest(path=path):
                (self.root / path).write_text(original.replace('0.1.0', '0.2.0'), encoding='utf-8')
                before = self.snapshot()
                self.command('check', ok=False)
                self.assertEqual(before, self.snapshot())
                (self.root / path).write_text(original, encoding='utf-8')
        self.assertEqual(baseline, self.snapshot())

    def test_future_set_synchronizes_only_first_party_and_preserves_remote_ios(self):
        eas = (self.root / 'mobile/ecoright-mobile/eas.json').read_bytes()
        self.command('set', '2.17.3', '--android-code', '129')
        self.command('check')
        self.assertEqual(self.command('get').stdout.strip(), '2.17.3')
        app = self.data('mobile/ecoright-mobile/app.json')['expo']
        self.assertEqual(app['android']['versionCode'], 129)
        self.assertEqual(app['ios']['buildNumber'], '97')
        self.assertEqual(eas, (self.root / 'mobile/ecoright-mobile/eas.json').read_bytes())
        lock = self.data('mobile/ecoright-mobile/package-lock.json')
        self.assertEqual(lock['version'], '2.17.3')
        self.assertEqual(lock['packages']['']['version'], '2.17.3')
        self.assertEqual(lock['packages']['node_modules/third-party'], {'version': '0.1.0', 'integrity': 'unchanged'})
        self.assertEqual(self.data('mobile/ecoright-mobile/package.json')['dependencies'], {'third-party': '0.1.0'})
        self.assertIn('name = "dependency"\nversion = "0.1.0"', (self.root / 'Cargo.lock').read_text())
        self.assertIn("SCHEMA_VERSION = '0.1.0'", (self.root / 'web/assets/app.js').read_text())
        self.assertIn('href="/0.1.0.apk"', (self.root / 'web/site/index.html').read_text())
        self.assertIn('Dependency 0.1.0 unchanged', (self.root / 'README.md').read_text())
        self.command('set', '3.0.0')
        self.assertEqual(self.command('get', '--field', 'android-code').stdout.strip(), '129')

    def test_new_version_clears_old_binary_metadata_not_relabels(self):
        path = self.root / 'web/site/assets/releases.json'
        old = {'version': '0.1.0', 'android': {'version': '0.1.0', 'build': '5', 'file': 'ecoright-0.1.0-5.apk'}, 'ios': {'version': '0.1.0', 'build': '97'}}
        path.write_text(json.dumps(old))
        self.command('set', '0.1.0')
        self.assertEqual(self.data(str(path.relative_to(self.root))), old)
        self.command('set', '0.2.0')
        self.assertEqual(self.data(str(path.relative_to(self.root))), {'version': '0.2.0', 'android': None, 'ios': None})

    def test_source_spans_are_checked_and_updated_without_fixed_count(self):
        path = self.root / 'web/site/index.html'
        for count in (1, 3):
            with self.subTest(count=count):
                path.write_text('<meta name="ecoright-version" content="0.1.0">\n' + '<span data-source-version>0.1.0</span>\n' * count)
                # A single static span may drift even when the meta is correct.
                path.write_text(path.read_text().replace('>0.1.0</span>', '>0.9.0</span>', 1))
                before = self.snapshot()
                self.command('check', ok=False)
                self.assertEqual(before, self.snapshot())
                self.command('set', '0.2.0')
                self.assertEqual(path.read_text().count('>0.2.0</span>'), count)
                self.command('check')
                self.command('set', '0.1.0')
        path.write_text('<meta name="ecoright-version" content="0.1.0">')
        before = self.snapshot()
        self.command('set', '0.2.0', ok=False)
        self.assertEqual(before, self.snapshot())

    def test_validates_all_targets_before_writing(self):
        (self.root / 'README.md').write_text('missing required Version line')
        before = self.snapshot()
        self.command('set', '0.3.0', '--android-code', '6', ok=False)
        self.assertEqual(before, self.snapshot())

    def test_invalid_and_duplicate_fields_rejected_without_writes(self):
        for invalid in ('v0.2.0', '0.2', '01.2.0', '0.2.0\nmalicious', '0.2.0-beta.1'):
            with self.subTest(version=invalid):
                before = self.snapshot()
                self.command('set', invalid, ok=False)
                self.assertEqual(before, self.snapshot())
        for number in ('0', '-1', '2100000001'):
            self.command('set', '0.2.0', '--android-code', number, ok=False)
        path = self.root / 'web/assets/app.js'
        path.write_text(path.read_text() + "const VERSION = '0.1.0';\n")
        before = self.snapshot()
        self.command('set', '0.2.0', ok=False)
        self.assertEqual(before, self.snapshot())

    def test_ignored_native_check_is_explicit(self):
        path = self.root / 'mobile/ecoright-mobile/android/app/build.gradle'
        path.parent.mkdir(parents=True)
        path.write_text('android {\n defaultConfig {\n  versionName "1.5.0"\n  versionCode 4\n }\n}\n')
        self.command('check')
        before = self.snapshot()
        result = self.command('check', '--android-native', ok=False)
        self.assertIn('omit --no-prebuild', result.stderr)
        self.assertEqual(before, self.snapshot())
        path.write_text(path.read_text().replace('1.5.0', '0.1.0').replace('versionCode 4', 'versionCode 5'))
        self.command('check', '--android-native')

    def test_python39_syntax_and_no_tomllib_requirement(self):
        for name in ('project-version.py', 'check-mobile-artifact.py'):
            text = (ROOT / 'scripts' / name).read_text()
            ast.parse(text, feature_version=(3, 9))
            self.assertNotIn('import tomllib', text)

    def test_android_bump_and_public_install_fail_before_tools(self):
        bash = shutil.which('bash')
        for script, args in (('android-build.sh', ['--bump', 'patch']), ('build-public.sh', ['android', '--install']), ('build-public.sh', [])):
            result = subprocess.run([bash, str(ROOT / 'scripts' / script), *args], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
        self.assertIn('project-version.py set', subprocess.run([bash, str(ROOT / 'scripts/android-build.sh'), '--bump', 'patch'], capture_output=True, text=True).stderr)


if __name__ == '__main__':
    unittest.main()
