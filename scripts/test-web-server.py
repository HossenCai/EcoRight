#!/usr/bin/env python3
"""Exercise the consumer static server through HTTP, including path escapes."""
import http.client
import importlib.util
from functools import partial
from http.server import ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
import unittest

spec = importlib.util.spec_from_file_location('serve_web', Path(__file__).with_name('serve-web.py'))
serve_web = importlib.util.module_from_spec(spec)
spec.loader.exec_module(serve_web)


class ConsumerServerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = TemporaryDirectory()
        root = Path(cls.tmp.name)
        (root / 'assets').mkdir()
        (root / 'admin').mkdir()
        (root / 'index.html').write_text('consumer page')
        (root / 'privacy.html').write_text('privacy page')
        (root / 'assets/app.js').write_text('consumer script')
        (root / 'admin/index.html').write_text('admin page')
        (root / 'assets/leak.html').symlink_to(root / 'admin/index.html')
        (root / 'assets/admin').symlink_to(root / 'admin', target_is_directory=True)
        cls.server = ThreadingHTTPServer(('127.0.0.1', 0), partial(serve_web.NoCacheHandler, directory=str(root)))
        cls.thread = Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()
        cls.thread.join()
        cls.tmp.cleanup()

    def request(self, method, path):
        conn = http.client.HTTPConnection(*self.server.server_address, timeout=5)
        try:
            conn.request(method, path)
            response = conn.getresponse()
            return response.status, dict(response.getheaders()), response.read()
        finally:
            conn.close()

    def test_consumer_files(self):
        for path, expected in [('/', b'consumer page'), ('/index.html', b'consumer page'), ('/privacy', b'privacy page'), ('/privacy.html', b'privacy page'), ('/assets/app.js?v=1', b'consumer script')]:
            for method in ('GET', 'HEAD'):
                with self.subTest(path=path, method=method):
                    status, headers, body = self.request(method, path)
                    self.assertEqual(status, 200)
                    self.assertIn('no-store', headers['Cache-Control'])
                    self.assertEqual(body, expected if method == 'GET' else b'')

    def test_non_consumer_paths_are_not_exposed(self):
        paths = [
            '/admin', '/admin/', '/admin/index.html', '/admin/admin.js',
            '/api/admin/system', '/api/classify', '/api/evaluate/jobs', '/uploads/file.jpg',
            '/%61dmin/', '/%2561dmin/', '//admin/', '/assets/', '/assets/missing.js',
            '/assets/../admin/index.html', '/assets/%2e%2e/admin/index.html',
            '/assets/%2e%2e%2fadmin/index.html', '/assets/%252e%252e/admin/index.html',
            '/assets/%5c../admin/index.html', '/assets/%00',
            '/assets/leak.html', '/assets/admin/index.html', '/.env', '/missing',
        ]
        for path in paths:
            for method in ('GET', 'HEAD'):
                with self.subTest(path=path, method=method):
                    status, _, body = self.request(method, path)
                    self.assertEqual(status, 404)
                    self.assertNotIn(b'admin page', body)


if __name__ == '__main__':
    unittest.main()
