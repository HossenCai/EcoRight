#!/usr/bin/env python3
"""Offline tests for release staging, deployment config checks and verification."""
import ast
import hashlib
import importlib.util
import json
from pathlib import Path
import plistlib
import shutil
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


stage_tool = load('stage_mobile_release', ROOT / 'scripts/stage-mobile-release.py')
config_tool = load('deploy_config', ROOT / 'scripts/check-deploy-config.py')
verify_tool = load('verify_vps_release', ROOT / 'scripts/verify-vps-release.py')


class ReleaseWorkflowTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        files = {
            'Cargo.toml': '[workspace.package]\nversion = "0.1.0"\n',
            'mobile/ecoright-mobile/app.json': json.dumps({
                'expo': {
                    'version': '0.1.0',
                    'android': {'versionCode': 5, 'package': 'com.ecoright.mobile'},
                    'ios': {'bundleIdentifier': 'com.ecoright.mobile'},
                }
            }),
            'web/site/assets/releases.json': json.dumps({'version': '0.1.0', 'android': None, 'ios': None}),
            'deploy/vps_docker/.env': (
                'ECORIGHT_VERSION=0.1.0\nAPI_BIND=127.0.0.1\nAPI_PORT=3006\n'
                'WEB_BIND=127.0.0.1\nWEB_PORT=8086\n'
            ),
            'deploy/vps_docker/.api.env': (
                'ADMIN_TOKEN=' + 'a' * 48 + '\n'
                'LLM_PROVIDER=openai\nLLM_POOL_ENABLED=1\n'
                'LLM_EP_1_BASE_URL=https://one.example/v1\nLLM_EP_1_MODEL=model-one\nLLM_EP_1_KEY_ENV=ONE_KEY\n'
                'LLM_EP_2_BASE_URL=https://two.example/v1\nLLM_EP_2_MODEL=model-two\nLLM_EP_2_KEY_ENV=TWO_KEY\n'
                'ONE_KEY=' + 'x' * 20 + '\nTWO_KEY=' + 'y' * 20 + '\n'
            ),
        }
        for name, content in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding='utf-8')
        for name in ('check-mobile-artifact.py', 'project-version.py', 'check-deploy-config.py'):
            target = self.root / 'scripts' / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / 'scripts' / name, target)
        (self.root / 'deploy/vps_docker/downloads').mkdir(parents=True)

    def manifest(self):
        return json.loads((self.root / 'web/site/assets/releases.json').read_text())

    def fake_android(self, data=b'apk-fixture', build='5', version='0.1.0'):
        artifact = self.root / 'input.apk'
        artifact.write_bytes(data)
        metadata = {
            'version': version, 'build': build, 'file': artifact.name,
            'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(),
            'platform': 'android', 'package': 'com.ecoright.mobile', 'signing_verified': False,
        }
        module = mock.Mock()
        module.inspect.return_value = metadata
        return artifact, metadata, module

    def test_stage_android_copies_versioned_name_updates_manifest_and_sidecars(self):
        artifact, metadata, fake = self.fake_android()
        with mock.patch.object(stage_tool, '_artifact_tool', return_value=fake):
            result, entry, staged = stage_tool.stage(self.root, artifact)
        self.assertEqual(staged.name, 'ecoright-0.1.0-5.apk')
        self.assertEqual(staged.read_bytes(), b'apk-fixture')
        self.assertEqual(entry['bytes'], len(b'apk-fixture'))
        self.assertEqual(entry['sha256'], metadata['sha256'])
        self.assertEqual(self.manifest()['android'], entry)
        self.assertIsNone(self.manifest()['ios'])
        self.assertTrue(Path(str(staged) + '.metadata.json').is_file())
        self.assertIn(metadata['sha256'], Path(str(staged) + '.sha256').read_text())
        self.assertEqual(result['file'], 'ecoright-0.1.0-5.apk')
        self.assertEqual((self.root / 'deploy/vps_docker/downloads').stat().st_mode & 0o777, 0o755)

    def test_stage_is_idempotent_but_rejects_changed_existing_bytes(self):
        artifact, _, fake = self.fake_android()
        with mock.patch.object(stage_tool, '_artifact_tool', return_value=fake):
            stage_tool.stage(self.root, artifact)
            stage_tool.stage(self.root, artifact)
            artifact.write_bytes(b'different-apk')
            fake.inspect.return_value.update(bytes=13, sha256=hashlib.sha256(b'different-apk').hexdigest())
            with self.assertRaisesRegex(ValueError, 'different file already exists'):
                stage_tool.stage(self.root, artifact)
            stage_tool.stage(self.root, artifact, replace=True)
        self.assertEqual((self.root / 'deploy/vps_docker/downloads/ecoright-0.1.0-5.apk').read_bytes(), b'different-apk')

    def test_stage_rejects_wrong_manifest_version_and_symlink(self):
        artifact, _, fake = self.fake_android()
        manifest = self.root / 'web/site/assets/releases.json'
        manifest.write_text(json.dumps({'version': '9.9.9', 'android': None, 'ios': None}))
        with mock.patch.object(stage_tool, '_artifact_tool', return_value=fake):
            with self.assertRaisesRegex(ValueError, 'manifest version'):
                stage_tool.stage(self.root, artifact)
        manifest.write_text(json.dumps({'version': '0.1.0', 'android': None, 'ios': None}))
        link = self.root / 'link.apk'
        link.symlink_to(artifact)
        with self.assertRaisesRegex(ValueError, 'regular file'):
            stage_tool.stage(self.root, link)

    def test_stage_ipa_requires_website_distribution_and_records_installation(self):
        artifact = self.root / 'ecoright-0.1.0-97.ipa'
        with zipfile.ZipFile(artifact, 'w') as archive:
            archive.writestr('Payload/EcoRight.app/Info.plist', plistlib.dumps({
                'CFBundleShortVersionString': '0.1.0',
                'CFBundleVersion': '97',
                'CFBundleIdentifier': 'com.ecoright.mobile',
            }, fmt=plistlib.FMT_BINARY))
        with self.assertRaisesRegex(ValueError, 'distribution ad-hoc or development'):
            stage_tool.stage(self.root, artifact)
        _, entry, staged = stage_tool.stage(self.root, artifact, distribution='ad-hoc')
        self.assertEqual(staged.name, 'ecoright-0.1.0-97.ipa')
        self.assertEqual(entry['distribution'], 'ad-hoc')
        self.assertIn('registered', entry['installation'])

    def test_deploy_config_accepts_valid_pool_and_reports_count(self):
        errors, count = config_tool.validate(self.root)
        self.assertEqual(errors, [])
        self.assertEqual(count, 2)

    def test_deploy_config_rejects_gaps_duplicates_and_missing_key_target(self):
        path = self.root / 'deploy/vps_docker/.api.env'
        original = path.read_text()
        path.write_text(original.replace('LLM_EP_1_BASE_URL=https://one.example/v1\n', ''))
        errors, _ = config_tool.validate(self.root)
        self.assertTrue(any('contiguous' in error or 'orphaned' in error for error in errors), errors)
        path.write_text(original + 'TWO_KEY=duplicate\n')
        errors, _ = config_tool.validate(self.root)
        self.assertTrue(any('duplicate variable' in error for error in errors), errors)
        path.write_text(original.replace('LLM_EP_2_KEY_ENV=TWO_KEY', 'LLM_EP_2_KEY_ENV=MISSING_KEY'))
        errors, _ = config_tool.validate(self.root)
        self.assertTrue(any('missing/empty variable' in error for error in errors), errors)

    def test_deploy_config_rejects_bad_url_malformed_line_and_bad_single_endpoint(self):
        path = self.root / 'deploy/vps_docker/.api.env'
        original = path.read_text()
        path.write_text(original.replace('https://one.example/v1', 'one.example/v1'))
        errors, _ = config_tool.validate(self.root)
        self.assertTrue(any('BASE_URL' in error for error in errors), errors)
        path.write_text(original.replace('ADMIN_TOKEN=', 'i# broken\nADMIN_TOKEN=', 1))
        errors, _ = config_tool.validate(self.root)
        self.assertTrue(any('malformed line' in error for error in errors), errors)
        path.write_text('ADMIN_TOKEN=' + 'a' * 48 + '\nLLM_PROVIDER=openai\nLLM_POOL_ENABLED=0\n')
        errors, _ = config_tool.validate(self.root)
        self.assertTrue(any('single-endpoint' in error for error in errors), errors)

    def test_deploy_config_output_does_not_contain_secrets(self):
        result = __import__('subprocess').run(
            [sys.executable, '-B', str(ROOT / 'scripts/check-deploy-config.py'), '--root', str(self.root)],
            capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        for secret in ('x' * 20, 'y' * 20, 'a' * 48):
            self.assertNotIn(secret, result.stdout + result.stderr)

    def test_verify_release_checks_version_manifest_file_hash_and_head_length(self):
        artifact = self.root / 'deploy/vps_docker/downloads/ecoright-0.1.0-5.apk'
        data = b'verified-apk'
        artifact.write_bytes(data)
        digest = hashlib.sha256(data).hexdigest()
        manifest = {
            'version': '0.1.0',
            'android': {'version': '0.1.0', 'build': '5', 'file': artifact.name,
                        'bytes': len(data), 'sha256': digest},
            'ios': None,
        }
        (self.root / 'web/site/assets/releases.json').write_text(json.dumps(manifest))
        html = '<meta name="ecoright-version" content="0.1.0">'

        def fake_request(port, method, path, headers=None, limit=0):
            if path == '/health':
                return 200, {}, b'OK'
            if path == '/api/admin/system':
                self.assertEqual(headers.get('X-Admin-Token'), 'a' * 48)
                return 200, {}, json.dumps({'version': '0.1.0'}).encode()
            if path == '/nginx-health':
                return 200, {}, b'healthy'
            if path == '/':
                self.assertEqual(headers.get('Host'), 'ecoright.net')
                return 200, {}, html.encode()
            if path == '/assets/releases.json':
                return 200, {}, json.dumps(manifest).encode()
            if path == '/download/ecoright-0.1.0-5.apk':
                return 200, {'content-length': str(len(data))}, b''
            raise AssertionError((port, method, path))

        with mock.patch.object(verify_tool, 'request', side_effect=fake_request):
            self.assertTrue(verify_tool.verify(self.root, 'edge'))

        def wrong_length(port, method, path, headers=None, limit=0):
            status, response_headers, body = fake_request(port, method, path, headers, limit)
            if path.startswith('/download/'):
                response_headers = {'content-length': '1'}
            return status, response_headers, body

        with mock.patch.object(verify_tool, 'request', side_effect=wrong_length):
            with self.assertRaisesRegex(ValueError, 'Content-Length'):
                verify_tool.verify(self.root, 'edge')

    def test_new_python_scripts_parse_with_python39_syntax(self):
        for name in ('stage-mobile-release.py', 'check-deploy-config.py', 'verify-vps-release.py'):
            source = (ROOT / 'scripts' / name).read_text(encoding='utf-8')
            ast.parse(source, feature_version=(3, 9))

    def test_manifest_validator_rejects_bad_names_and_ios_claims(self):
        self.assertEqual(verify_tool.manifest_issues({'version': '0.1.0', 'android': None, 'ios': None}, '0.1.0'), [])
        bad = {'version': '0.1.0', 'android': {'version': '0.1.0', 'build': '5',
                                               'file': 'ecoright-latest.apk', 'bytes': 1, 'sha256': 'a' * 64}, 'ios': None}
        self.assertTrue(any('filename' in issue for issue in verify_tool.manifest_issues(bad, '0.1.0')))
        ios = {'version': '0.1.0', 'android': None, 'ios': {'version': '0.1.0', 'build': '97',
               'file': 'ecoright-0.1.0-97.ipa', 'bytes': 1, 'sha256': 'a' * 64,
               'distribution': 'store', 'installation': 'App Store'}}
        self.assertTrue(any('distribution' in issue for issue in verify_tool.manifest_issues(ios, '0.1.0')))


if __name__ == '__main__':
    unittest.main()
