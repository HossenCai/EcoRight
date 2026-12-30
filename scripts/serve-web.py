#!/usr/bin/env python3
"""Serve only the consumer index and assets, without browser caching."""
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote


class NoCacheHandler(SimpleHTTPRequestHandler):
    def send_head(self):
        try:
            path = unquote(self.path.split('?', 1)[0].split('#', 1)[0], errors='strict')
            root = Path(self.directory).resolve()
            if path in ('/', '/index.html'):
                target = root / 'index.html'
                allowed = target.resolve() == target and target.is_file()
            elif path in ('/privacy', '/privacy.html'):
                # Both app stores require a public privacy policy; keep it
                # reachable from the consumer entry point in local runs too.
                target = root / 'privacy.html'
                allowed = target.resolve() == target and target.is_file()
                if allowed:
                    # SimpleHTTPRequestHandler maps self.path, not `target`.
                    self.path = '/privacy.html'
            else:
                parts = path.split('/')
                allowed = (
                    path.startswith('/assets/')
                    and not any(part in ('.', '..') for part in parts)
                    and '\\' not in path
                    and '\x00' not in path
                )
                if allowed:
                    target = (root / path.lstrip('/')).resolve()
                    relative = target.relative_to(root)
                    allowed = relative.parts[0] == 'assets' and target.is_file()
        except (ValueError, OSError, UnicodeError):
            allowed = False
        if not allowed:
            self.send_error(404, 'Not found')
            return None
        return super().send_head()

    def end_headers(self) -> None:
        self.send_header('Cache-Control', 'no-cache, no-store, must-revalidate')
        self.send_header('Pragma', 'no-cache')
        self.send_header('Expires', '0')
        super().end_headers()

    def log_message(self, *args) -> None:  # quiet by default
        pass


def main() -> int:
    if len(sys.argv) < 3:
        print('usage: serve-web.py <port> <directory> [bind]', file=sys.stderr)
        return 2
    port = int(sys.argv[1])
    directory = sys.argv[2]
    bind = sys.argv[3] if len(sys.argv) > 3 else '0.0.0.0'
    handler = partial(NoCacheHandler, directory=directory)
    httpd = ThreadingHTTPServer((bind, port), handler)
    print(f'EcoRight consumer web served at http://{bind}:{port}/ (no-cache) | root: {directory}')
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        httpd.server_close()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
