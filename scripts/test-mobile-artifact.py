#!/usr/bin/env python3
"""Artifact reader tests with local fixtures, not native/signing builds."""
import hashlib
import importlib.util
import json
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / 'scripts/check-mobile-artifact.py'
spec = importlib.util.spec_from_file_location('mobile_artifact', SCRIPT)
artifact = importlib.util.module_from_spec(spec)
spec.loader.exec_module(artifact)


class ArtifactTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def ipa(self, version='0.1.0', build='97', filename='ecoright-0.1.0-97.ipa', package='com.ecoright.mobile', binary=True):
        path = self.root / filename
        with zipfile.ZipFile(path, 'w') as archive:
            archive.writestr('Payload/EcoRight.app/Info.plist', plistlib.dumps({
                'CFBundleShortVersionString': version,
                'CFBundleVersion': build,
                'CFBundleIdentifier': package,
            }, fmt=plistlib.FMT_BINARY if binary else plistlib.FMT_XML))
        return path

    def command(self, path, *args, ok=True):
        result = subprocess.run([sys.executable, '-B', str(SCRIPT), str(path), '--expected-version', '0.1.0', *args], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0 if ok else 1, result.stdout + result.stderr)
        return result

    def test_ipa_reads_actual_binary_plist_independent_build_and_checksum(self):
        path = self.ipa()
        result = artifact.inspect(path, '0.1.0', expected_package='com.ecoright.mobile')
        self.assertEqual(result['build'], '97')
        self.assertEqual(result['version'], '0.1.0')
        self.assertEqual(result['sha256'], hashlib.sha256(path.read_bytes()).hexdigest())
        self.assertEqual(result['bytes'], path.stat().st_size)
        self.assertFalse(result['signing_verified'])
        self.assertEqual(result['distribution'], 'unknown')
        self.assertIn('not a universal', result['installation'])

    def test_ipa_filename_does_not_override_actual_version_or_build(self):
        for version, build in (('1.5.0', '97'), ('0.1.0', '0'), ('0.1.0', ''), ('0.1.0', 97)):
            with self.subTest(version=version, build=build):
                path = self.ipa(version, build)
                with self.assertRaises(ValueError):
                    artifact.inspect(path, '0.1.0')
        with self.assertRaises(ValueError):
            artifact.inspect(self.ipa(), '0.1.0', expected_build='98')

    def test_xml_plist_and_distribution_do_not_claim_signature_verified(self):
        path = self.ipa(build='97.2', binary=False)
        result = artifact.inspect(path, '0.1.0', distribution='ad-hoc')
        self.assertEqual(result['build'], '97.2')
        self.assertIn('registered', result['installation'])
        self.assertFalse(result['signing_verified'])

    def test_ipa_rejects_multiple_apps_missing_metadata_or_wrong_bundle(self):
        path = self.ipa()
        with zipfile.ZipFile(path, 'a') as archive:
            archive.writestr('Payload/Other.app/Info.plist', b'not a plist')
        with self.assertRaises(ValueError):
            artifact.ipa_metadata(path)
        path = self.ipa(filename='empty.ipa')
        with zipfile.ZipFile(path, 'w') as archive:
            archive.writestr('not-an-app.txt', 'not a native binary')
        with self.assertRaises(ValueError):
            artifact.ipa_metadata(path)
        with self.assertRaises(ValueError):
            artifact.inspect(self.ipa(package='com.other.app'), '0.1.0', expected_package='com.ecoright.mobile')

    def test_apk_reads_aapt_metadata_not_filename(self):
        path = self.root / 'ecoright-0.1.0-5.apk'
        path.write_bytes(b'fixture only; reader output mocked')
        output = "package: name='com.ecoright.mobile' versionCode='5' versionName='0.1.0' platformBuildVersionName='16'\napplication-label:'EcoRight'\n"
        with mock.patch.object(artifact, 'run', return_value=output) as run:
            result = artifact.inspect(path, '0.1.0', '5', 'com.ecoright.mobile', aapt='/sdk/aapt')
            run.assert_called_once_with(['/sdk/aapt', 'dump', 'badging', str(path)])
            self.assertEqual(result['platform'], 'android')
        with mock.patch.object(artifact, 'run', return_value=output.replace("versionName='0.1.0'", "versionName='1.5.0'")):
            with self.assertRaises(ValueError):
                artifact.inspect(path, '0.1.0', aapt='/sdk/aapt')
        with mock.patch.object(artifact, 'run', return_value=output):
            with self.assertRaises(ValueError):
                artifact.inspect(path, '0.1.0', '6', aapt='/sdk/aapt')

    def test_aab_reads_bundletool_manifest_actual_values(self):
        path = self.root / 'ecoright-0.1.0-5.aab'
        path.write_bytes(b'fixture only')
        jar = self.root / 'bundletool.jar'
        jar.write_bytes(b'not executed')
        manifest = '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.ecoright.mobile" android:versionCode="5" android:versionName="0.1.0" />'
        with mock.patch.object(artifact, 'run', return_value=manifest) as run:
            result = artifact.inspect(path, '0.1.0', '5', bundletool=str(jar))
            self.assertEqual(result['build'], '5')
            self.assertIn('--bundle=' + str(path), run.call_args[0][0])
        with mock.patch.object(artifact, 'run', return_value=manifest.replace('versionCode="5"', 'versionCode="4"')):
            with self.assertRaises(ValueError):
                artifact.inspect(path, '0.1.0', '5', bundletool=str(jar))
        with self.assertRaises(ValueError):
            artifact.aab_metadata(path, str(self.root / 'missing.jar'))

    def test_cli_is_read_only_by_default_and_emits_manifest_fields(self):
        path = self.ipa()
        before = path.read_bytes()
        result = json.loads(self.command(path, '--json', '--distribution', 'ad-hoc').stdout)
        self.assertTrue({'version', 'build', 'file', 'bytes', 'sha256', 'distribution', 'installation'}.issubset(result))
        self.assertEqual(result['file'], path.name)
        self.assertEqual(path.read_bytes(), before)
        self.assertEqual(list(self.root.iterdir()), [path])
        self.command(path, '--expected-build', '98', ok=False)
        self.assertEqual(list(self.root.iterdir()), [path])

    def test_explicit_sidecars_and_sha256_verification(self):
        path = self.ipa()
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        self.command(path, '--write-sidecars', '--sha256', digest)
        metadata = json.loads(Path(str(path) + '.metadata.json').read_text())
        self.assertEqual(metadata['sha256'], digest)
        self.assertEqual(Path(str(path) + '.sha256').read_text(), digest + '  ' + path.name + '\n')
        self.command(path, '--sha256', digest.upper())
        self.command(path, '--sha256', '0' * 64, ok=False)
        self.command(path, '--sha256', 'not-a-digest', ok=False)

    def test_unknown_format_or_unsafe_basename_rejected(self):
        path = self.root / 'ios-export.zip'
        path.write_bytes(b'not IPA')
        with self.assertRaisesRegex(ValueError, 'Expo JS export'):
            artifact.inspect(path, '0.1.0')
        path = self.ipa(filename='bad name.ipa')
        with self.assertRaisesRegex(ValueError, 'basename'):
            artifact.inspect(path, '0.1.0')


if __name__ == '__main__':
    unittest.main()
