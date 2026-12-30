#!/usr/bin/env python3
"""API regression tests; uses only local mock inference and temp data.

Run `cargo build --locked -p ecoright-api`, then `python3 scripts/test-api.py`.
No running deployment, .env, real credentials or model service is used.
"""
import contextlib
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.request
import uuid
import zlib

ROOT = Path(__file__).resolve().parent.parent
BINARY = Path(os.environ.get('ECORIGHT_TEST_BINARY', ROOT / 'target/debug/ecoright-api'))
TOKEN = 'local-regression-fixture-token'


def png():
    def chunk(kind, data):
        return struct.pack('!I', len(data)) + kind + data + struct.pack('!I', zlib.crc32(kind + data))
    return (b'\x89PNG\r\n\x1a\n'
            + chunk(b'IHDR', struct.pack('!IIBBBBB', 1, 1, 8, 2, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(b'\x00\x00\xff\x00')) + chunk(b'IEND', b''))


class Api:
    def __init__(self, base, data):
        self.base = base
        self.data = Path(data)

    def request(self, path, method='GET', body=None, headers=None):
        headers = dict(headers or {})
        if isinstance(body, dict):
            body = json.dumps(body).encode()
            headers['Content-Type'] = 'application/json'
        req = urllib.request.Request(self.base + path, body, headers, method=method)
        try:
            response = urllib.request.urlopen(req, timeout=10)
        except urllib.error.HTTPError as error:
            response = error
        with response:
            return response.status, response.read()

    def multipart(self, path, fields, session, consent=False):
        boundary = 'regression-' + uuid.uuid4().hex
        body = bytearray()
        for name, filename, data in fields:
            body.extend(f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"'.encode())
            if filename:
                body.extend(f'; filename="{filename}"\r\nContent-Type: image/png'.encode())
            body.extend(b'\r\n\r\n' + data + b'\r\n')
        body.extend(f'--{boundary}--\r\n'.encode())
        return self.request(path, 'POST', bytes(body), {
            'Content-Type': 'multipart/form-data; boundary=' + boundary,
            'X-Session-Id': session, 'X-Training-Consent': str(consent).lower(),
        })


def environment(data, port, **overrides):
    env = {
        'PATH': os.environ['PATH'], 'LLM_PROVIDER': 'mock', 'LLM_MODEL': 'mock',
        'ECORIGHT_BIND': '127.0.0.1', 'ECORIGHT_PORT': str(port),
        'ECORIGHT_DATA_DIR': str(data), 'ECORIGHT_RULES_DIR': str(ROOT / 'rules'),
        'ECORIGHT_DEFAULT_CONSENT': 'false', 'ECORIGHT_STORE_UNCONSENTED': 'false',
        'ADMIN_TOKEN': TOKEN, 'RUST_LOG': 'error',
    }
    return {**env, **overrides}


@contextlib.contextmanager
def server(**overrides):
    with tempfile.TemporaryDirectory(prefix='ecoright-api-test-') as data:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        api = Api(f'http://127.0.0.1:{port}', data)
        with (Path(data) / 'server.log').open('w') as log:
            proc = subprocess.Popen([str(BINARY)], cwd=ROOT,
                                    env=environment(data, port, **overrides), stdout=log, stderr=log)
            try:
                for _ in range(100):
                    if proc.poll() is not None:
                        raise RuntimeError('Test API exited; check startup configuration')
                    try:
                        if api.request('/health')[0] == 200:
                            break
                    except OSError:
                        time.sleep(0.05)
                else:
                    raise RuntimeError('Test API startup timed out')
                yield api
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()


class AdminTests(unittest.TestCase):
    def test_all_admin_route_families_require_token(self):
        with server() as api:
            for path in ['/api/admin/overview', '/api/admin/system', '/api/admin/traffic',
                         '/api/admin/dataset/stats', '/api/admin/dataset/records',
                         '/api/admin/dataset/records/missing', '/api/admin/dataset/export',
                         '/api/admin/conversations', '/api/admin/llm/pool',
                         '/api/admin/rules', '/api/admin/images/missing']:
                for headers in [{}, {'X-Admin-Token': 'wrong'}]:
                    with self.subTest(path=path, headers=headers):
                        self.assertEqual(api.request(path, headers=headers)[0], 401)
            status, body = api.request('/api/admin/system', headers={'X-Admin-Token': TOKEN})
            self.assertEqual(status, 200)
            expected = subprocess.check_output(
                [os.sys.executable, '-B', str(ROOT / 'scripts/project-version.py'), 'get'], text=True).strip()
            self.assertEqual(json.loads(body)['version'], expected, 'built API must match the public source version')

    def test_query_tokens_are_rejected_and_debug_logs_omit_credentials(self):
        with server(RUST_LOG='ecoright_api=debug,tower_http=debug') as api:
            for path in ['/api/admin/system', '/api/admin/images/missing', '/api/admin/dataset/export']:
                status, _ = api.request(path + '?token=' + TOKEN)
                self.assertEqual(status, 401)
            api.request('/api/history/missing/image?session_id=private-log-fixture')
            # The server writes debug HTTP traces to this isolated temporary file.
            time.sleep(0.1)
            log = (api.data / 'server.log').read_text()
            self.assertIn('http_request', log)
            self.assertFalse(TOKEN in log, 'admin credential leaked into HTTP trace')
            self.assertNotIn('private-log-fixture', log)
            self.assertNotIn('session_id=', log)

    def test_insecure_local_development_is_explicit(self):
        with server(ADMIN_TOKEN='', ECORIGHT_INSECURE_LOCAL_ADMIN='true') as api:
            self.assertEqual(api.request('/api/admin/system')[0], 200)

    def test_invalid_admin_settings_fail_before_serving(self):
        for overrides in [{'ADMIN_TOKEN': ''}, {'ADMIN_TOKEN': '   '},
                          {'ECORIGHT_INSECURE_LOCAL_ADMIN': 'true', 'ECORIGHT_BIND': '0.0.0.0'}]:
            with self.subTest(settings=overrides), tempfile.TemporaryDirectory() as data:
                proc = subprocess.run([str(BINARY)], cwd=ROOT,
                                      env=environment(data, 0, **overrides),
                                      stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=10)
                self.assertNotEqual(proc.returncode, 0)
                self.assertFalse((Path(data) / 'uploads').exists())

    def test_smoke_test_succeeds_without_printing_admin_token(self):
        with server() as api:
            result = subprocess.run(['bash', str(ROOT / 'scripts/smoke-test.sh'), api.base],
                                    cwd=ROOT, env={**os.environ, 'ADMIN_TOKEN': TOKEN},
                                    capture_output=True, text=True, timeout=60)
            self.assertNotIn(TOKEN, result.stdout + result.stderr)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('21 passed, 0 failed', result.stdout)


@contextlib.contextmanager
def model_server():
    """Local OpenAI-compatible stand-in; record which models received calls."""
    calls = []
    failing = {'retired-model'}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            request = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            model = request['model']
            calls.append(model)
            failed = model in failing
            content = {'results': [], 'served_by': model}
            body = json.dumps({'error': 'unavailable'} if failed else {
                'choices': [{'message': {'content': json.dumps(content)}}],
            }).encode()
            self.send_response(503 if failed else 200)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    mock = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=mock.serve_forever, daemon=True)
    thread.start()
    try:
        yield f'http://127.0.0.1:{mock.server_port}/v1', calls, failing
    finally:
        mock.shutdown()
        mock.server_close()
        thread.join()


class ModelProvenanceTests(unittest.TestCase):
    def records(self, api):
        status, body = api.request('/api/admin/dataset/records', headers={'X-Admin-Token': TOKEN})
        self.assertEqual(status, 200, body)
        return json.loads(body)['records']

    def scan(self, api):
        return api.multipart('/api/classify', [('image', 'scan.png', png())], 'owner', True)

    def select(self, api, names):
        status, body = api.request('/api/admin/llm/pool', 'PUT', {'enabled': names},
                                   {'X-Admin-Token': TOKEN})
        self.assertEqual(status, 200, body)

    def test_pool_missing_credential_refuses_startup_before_any_model_call(self):
        with model_server() as (url, calls, _), tempfile.TemporaryDirectory() as data:
            env = environment(data, 0, LLM_PROVIDER='openai', LLM_POOL_ENABLED='1',
                              LLM_EP_1_BASE_URL=url, LLM_EP_1_MODEL='local',
                              LLM_EP_2_BASE_URL=url, LLM_EP_2_MODEL='cloud',
                              LLM_EP_2_KEY_ENV='MISSING_RELEASE_TEST_KEY')
            proc = subprocess.run([str(BINARY)], cwd=ROOT, env=env,
                                  capture_output=True, timeout=10)
            self.assertNotEqual(proc.returncode, 0)
            self.assertEqual(calls, [])
            self.assertIn(b'credential variable is missing or empty', proc.stderr)

    def test_disabled_pool_never_contacts_configured_cloud_endpoints(self):
        with model_server() as (url, calls, _), server(
            LLM_POOL_ENABLED='0', LLM_EP_1_BASE_URL=url, LLM_EP_1_MODEL='unused-cloud',
            LLM_EP_1_KEY_ENV='MISSING_RELEASE_TEST_KEY',
        ) as api:
            self.assertEqual(self.scan(api)[0], 200)
            self.assertEqual(calls, [])

    def test_mock_provenance_does_not_use_global_model_label(self):
        with server(LLM_MODEL='stale-global-model') as api:
            self.assertEqual(self.scan(api)[0], 200)
            record = self.records(api)[0]
            self.assertEqual(record['llm']['provider'], 'mock')
            self.assertEqual(record['llm']['model'], 'mock')
            self.assertNotIn('endpoint', record['llm'])

    def test_pool_records_actual_model_after_failover_and_selection(self):
        with model_server() as (url, calls, failing), server(
            LLM_PROVIDER='openai', LLM_MODEL='stale-global-model',
            LLM_POOL_ENABLED='1', LLM_STRATEGY='round_robin',
            LLM_EP_1_BASE_URL=url, LLM_EP_1_MODEL='retired-model',
            LLM_EP_2_BASE_URL=url, LLM_EP_2_MODEL='active-model',
            LLM_EP_3_BASE_URL=url, LLM_EP_3_MODEL='other-model',
        ) as api:
            self.assertEqual(self.scan(api)[0], 200)
            self.assertEqual(calls, ['retired-model', 'active-model'])
            record = self.records(api)[0]
            self.assertEqual(record['llm']['provider'], 'openai')
            self.assertEqual(record['llm']['model'], 'active-model')
            self.assertEqual(record['llm']['endpoint'], 'ep2')

            self.select(api, ['ep3'])
            self.assertEqual(self.scan(api)[0], 200)
            record = self.records(api)[0]
            self.assertEqual(record['llm']['model'], 'other-model')
            self.assertEqual(record['llm']['endpoint'], 'ep3')
            sidecar = next((api.data / 'uploads').glob(f"*/{record['file_id']}.json"))
            self.assertEqual(json.loads(sidecar.read_text())['record']['llm'], record['llm'])

            # Concurrent scans must carry their own provenance through storage.
            self.select(api, ['ep2', 'ep3'])
            with ThreadPoolExecutor(max_workers=4) as executor:
                responses = list(executor.map(lambda _: self.scan(api), range(4)))
            self.assertTrue(all(status == 200 for status, _ in responses))
            records = self.records(api)
            self.assertEqual(len(records), 6)
            for record in records:
                llm = record['llm']
                self.assertEqual(llm['model'], json.loads(llm['raw_response'])['served_by'])
                self.assertEqual(llm['endpoint'], {'active-model': 'ep2', 'other-model': 'ep3'}[llm['model']])
            self.assertEqual(calls.count('retired-model'), 1)

            # Failed records identify the last attempted endpoint as well.
            failing.add('other-model')
            self.select(api, ['ep3'])
            self.assertEqual(self.scan(api)[0], 503)
            record = self.records(api)[0]
            self.assertFalse(record['result']['success'])
            self.assertEqual(record['llm']['model'], 'other-model')
            self.assertEqual(record['llm']['endpoint'], 'ep3')
            self.assertNotIn('raw_response', record['llm'])


class PrivacyTests(unittest.TestCase):
    def scan(self, api, session, consent):
        status, body = api.multipart('/api/classify', [('image', 'scan.png', png())], session, consent)
        self.assertEqual(status, 200, body)
        return json.loads(body)

    def related(self, api, scan, session):
        common = {'session_id': session, 'record_id': scan['record_id']}
        feedback = api.request('/api/feedback', 'POST', {**common, 'file_id': scan['file_id'], 'rating': 'up'})
        turn = api.request('/api/conversation', 'POST', {**common, 'content': 'private test question'})
        self.assertEqual(feedback[0], 200)
        self.assertEqual(turn[0], 200)
        return [json.loads(response[1])['stored'] for response in [feedback, turn]]

    def assert_removed(self, api, scans):
        for path in api.data.rglob('*'):
            if path.is_file() and path.suffix in ('.json', '.jsonl'):
                content = path.read_text()
                for scan in scans:
                    self.assertNotIn(scan['record_id'], content, str(path))
                    self.assertNotIn(scan['file_id'], content, str(path))

    def seed_legacy_related(self, api, scan, session):
        # Old releases wrote related rows even when the training record was
        # skipped. Deletion must also repair those existing deployments.
        common = {'schema_version': '1.0', 'session_id': session,
                  'record_id': scan['record_id'], 'created_at': '2026-01-01T00:00:00Z'}
        rows = {
            'dataset/feedback.jsonl': {**common, 'feedback_id': str(uuid.uuid4()), 'file_id': scan['file_id']},
            'dataset/conversations/2026-01.jsonl': {
                **common, 'turn_id': str(uuid.uuid4()), 'role': 'user',
                'content': 'legacy private question', 'language': 'en', 'platform': 'web'},
        }
        for name, row in rows.items():
            with (api.data / name).open('a') as stream:
                stream.write(json.dumps(row) + '\n')

    def test_single_delete_with_and_without_training_consent(self):
        for consent in [True, False]:
            with self.subTest(consent=consent), server() as api:
                session = str(uuid.uuid4())
                scan = self.scan(api, session, consent)
                self.assertEqual(self.related(api, scan, session), [consent, consent])
                self.seed_legacy_related(api, scan, session)
                path = '/api/history/' + scan['file_id']
                self.assertEqual(api.request(path, 'DELETE', headers={'X-Session-Id': 'other'})[0], 404)
                self.assertEqual(api.request(path, 'DELETE', headers={'X-Session-Id': session})[0], 200)
                self.assert_removed(api, [scan])
                self.assertEqual(list((api.data / 'uploads').glob('*/*.jpg')), [])
                self.assertEqual(list((api.data / 'uploads').glob('*/*.json')), [])

    def test_clear_history_preserves_other_sessions(self):
        with server() as api:
            scans = [self.scan(api, 'owner', consent) for consent in [True, False]]
            other = self.scan(api, 'other', True)
            for scan in scans:
                self.seed_legacy_related(api, scan, 'owner')
            status, body = api.request('/api/history', 'DELETE', headers={'X-Session-Id': 'owner'})
            self.assertEqual(status, 200)
            self.assertEqual(json.loads(body)['deleted'], 2)
            self.assert_removed(api, scans)
            self.assertEqual(api.request('/api/history/' + other['file_id'] + '/image',
                                         headers={'X-Session-Id': 'other'})[0], 200)

    def test_deletion_error_is_reported_and_retry_finishes_cleanup(self):
        with server() as api:
            scan = self.scan(api, 'owner', True)
            self.related(api, scan, 'owner')
            metadata = api.data / 'uploads/metadata.json'
            backup = metadata.with_suffix('.backup')
            metadata.rename(backup)
            metadata.mkdir()  # deterministic I/O failure, even under root
            path = '/api/history/' + scan['file_id']
            try:
                self.assertEqual(api.request(path, 'DELETE', headers={'X-Session-Id': 'owner'})[0], 500)
            finally:
                metadata.rmdir()
                backup.rename(metadata)
            self.assertEqual(api.request(path, 'DELETE', headers={'X-Session-Id': 'owner'})[0], 200)
            self.assert_removed(api, [scan])

    def test_related_rows_require_existing_consented_record_and_owner(self):
        with server() as api:
            scan = self.scan(api, 'owner', True)
            self.assertEqual(self.related(api, scan, 'other'), [False, False])
            self.assertEqual(api.request('/api/history/' + scan['file_id'], 'DELETE',
                                         headers={'X-Session-Id': 'owner'})[0], 200)
            self.assertEqual(self.related(api, scan, 'owner'), [False, False])
            self.assert_removed(api, [scan])

    def test_concurrent_uploads_preserve_aggregate_metadata(self):
        with server() as api, ThreadPoolExecutor(max_workers=8) as workers:
            scans = list(workers.map(lambda _: self.scan(api, 'owner', False), range(16)))
            metadata = json.loads((api.data / 'uploads/metadata.json').read_text())
            self.assertEqual({row['file_id'] for row in metadata}, {s['file_id'] for s in scans})
            self.assertEqual(api.request('/api/history', 'DELETE', headers={'X-Session-Id': 'owner'})[0], 200)
            self.assert_removed(api, scans)

    def test_form_fields_do_not_override_session_or_consent_headers(self):
        with server() as api:
            status, body = api.multipart('/api/classify', [
                ('image', 'scan.png', png()), ('session_id', None, b'other'),
                ('consent', None, b'true')], 'owner', False)
            self.assertEqual(status, 200)
            scan = json.loads(body)
            self.assertEqual(scan['session_id'], 'owner')
            self.assertEqual(list((api.data / 'dataset/records').glob('*.jsonl')), [])
            self.assertEqual(api.request('/api/history/' + scan['file_id'], 'DELETE',
                                         headers={'X-Session-Id': 'owner'})[0], 200)
            self.assert_removed(api, [scan])


class ImageInputTests(unittest.TestCase):
    def test_all_image_endpoints_reject_invalid_content_before_persistence(self):
        cases = [('fake.png', b'plain text'), ('truncated.png', b'\x89PNG\r\n\x1a\n'),
                 ('wrong.jpg', png()), ('../escape.png', png()), ('empty.png', b''),
                 ('large.png', png() + b'\x00' * (10 * 1024 * 1024))]
        with server() as api:
            for path in ['/api/upload', '/api/classify', '/api/batch/classify']:
                for filename, data in cases:
                    with self.subTest(path=path, filename=filename):
                        status, body = api.multipart(path, [('image', filename, data)], 'owner')
                        self.assertEqual(status, 400, body)
            self.assertEqual(list((api.data / 'uploads').glob('*/*.jpg')), [])
            self.assertEqual(list((api.data / 'dataset/records').glob('*.jsonl')), [])

    def test_corrupt_and_oversized_dimensions_are_rejected(self):
        huge = bytearray(png())
        huge[16:24] = struct.pack('!II', 100_000, 100_000)
        huge[29:33] = struct.pack('!I', zlib.crc32(huge[12:29]))
        corrupt = bytearray(png())
        corrupt[-16] ^= 255  # corrupt the IDAT CRC without changing dimensions
        with server() as api:
            for data in [bytes(huge), bytes(corrupt)]:
                for path in ['/api/upload', '/api/classify', '/api/batch/classify']:
                    self.assertEqual(api.multipart(path, [('image', 'scan.png', data)], 'owner')[0], 400)

    def test_batch_validation_is_atomic_and_count_is_bounded(self):
        with server() as api:
            for fields in [[('image1', 'one.png', png()), ('image2', 'bad.png', b'bad')],
                           [('image' + str(n), 'scan.png', png()) for n in range(11)]]:
                self.assertEqual(api.multipart('/api/batch/classify', fields, 'owner')[0], 400)
                self.assertEqual(list((api.data / 'uploads').glob('*/*.jpg')), [])

    def test_valid_images_and_unicode_text_work_and_long_text_is_rejected(self):
        with server() as api:
            for path in ['/api/upload', '/api/classify', '/api/batch/classify']:
                fields = [('image', 'scan.png', png()), ('text', None, ('瓶' * 1000).encode())]
                self.assertEqual(api.multipart(path, fields, 'owner')[0], 200)
                fields[-1] = ('text', None, ('瓶' * 1001).encode())
                self.assertEqual(api.multipart(path, fields, 'owner')[0], 400)


if __name__ == '__main__':
    unittest.main()
