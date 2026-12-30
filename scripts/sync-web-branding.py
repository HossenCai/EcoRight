#!/usr/bin/env python3
"""Keep Web brand geometry and content-versioned icon links in sync (no dependencies)."""
import argparse
import base64
import hashlib
from pathlib import Path
import re
from urllib.parse import parse_qsl, quote, urlencode, urlsplit, urlunsplit
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
PAGES = ('web/index.html', 'web/site/index.html', 'web/admin/index.html', 'web/privacy.html')
FAVICONS = ('web/assets/favicon.svg', 'web/site/assets/favicon.svg', 'web/admin/favicon.svg')


def sync(root=ROOT, check=False):
    source = ET.parse(root / 'brand/icon.svg').getroot()
    mark = source.find('{http://www.w3.org/2000/svg}path')
    geometry = mark.attrib['d']
    pending = {}
    for name in FAVICONS:
        # Preserve each surface's palette and the favicon's optical-size transform.
        text = (root / name).read_text()
        pending[name] = re.sub(r'(<path\b[^>]*\bd=")[^"]*(")',
                               lambda m: m[1] + geometry + m[2], text)

    def asset(path):
        name = path.relative_to(root).as_posix()
        return pending[name].encode() if name in pending else path.read_bytes()

    for name in PAGES:
        text = (root / name).read_text()
        text = re.sub(r'(<path\b[^>]*\bdata-brand-mark\b[^>]*\bd=")[^"]*(")',
                      lambda m: m[1] + geometry + m[2], text)

        def icon_link(match):
            tag = match[0]
            rel = re.search(r'\brel="([^"]+)"', tag)
            href = re.search(r'\bhref="([^"]*)"', tag)
            if not rel or not href or not {'icon', 'apple-touch-icon'}.intersection(rel[1].split()):
                return tag
            embedded = re.search(r'\bdata-brand-favicon="(svg|png)"', tag)
            if embedded:
                kind = embedded[1]
                data = asset(root / ('web/assets/favicon.svg' if kind == 'svg' else 'web/assets/favicon-32.png'))
                if kind == 'svg':
                    svg = re.sub(r'<!--.*?-->', '', data.decode(), flags=re.S)
                    svg = re.sub(r'>\s+<', '><', svg).strip()
                    url = 'data:image/svg+xml,' + quote(svg, safe='')
                else:
                    url = 'data:image/png;base64,' + base64.b64encode(data).decode()
            else:
                parts = urlsplit(href[1])
                if parts.scheme or parts.netloc:
                    return tag
                path = (root / name).parent / parts.path
                # Icon paths in these pages are relative to their own static root.
                digest = hashlib.sha256(asset(path)).hexdigest()[:12]
                query = [(k, v) for k, v in parse_qsl(parts.query) if k != 'v']
                query.append(('v', digest))
                url = urlunsplit(parts._replace(query=urlencode(query)))
            return tag[:href.start(1)] + url + tag[href.end(1):]

        pending[name] = re.sub(r'<link\b[^>]*>', icon_link, text)

    changed = [name for name, text in pending.items() if (root / name).read_text() != text]
    for name in changed:
        if not check:
            (root / name).write_text(pending[name])
        print(('Out of date: ' if check else 'Updated: ') + name)
    if not changed:
        print('Web branding is in sync.')
    return not (check and changed)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='fail instead of writing stale branding')
    args = parser.parse_args()
    raise SystemExit(0 if sync(check=args.check) else 1)
