#!/usr/bin/env python3
"""Offline release contracts; not a substitute for a legal/secret/dependency audit."""
from pathlib import Path
import base64
import hashlib
from html.parser import HTMLParser
import importlib.util
import re
import shutil
import struct
from tempfile import TemporaryDirectory
import unittest
from urllib.parse import parse_qs, unquote, urlsplit
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
NOTICES = ('LICENSE-MIT', 'LICENSE-APACHE', 'LICENSE-CONTENT', 'TRADEMARKS.md',
           'THIRD_PARTY_NOTICES.md')
NGINX = ('nginx.conf', 'deploy/pi/nginx.conf', 'deploy/vps/nginx.conf',
         'deploy/vps_docker/nginx.conf')


class BrandingHTML(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.icons = []
        self.marks = []
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == 'link' and {'icon', 'apple-touch-icon'}.intersection(attrs.get('rel', '').split()):
            self.icons.append(attrs)
        if tag == 'path' and 'data-brand-mark' in attrs:
            self.marks.append(attrs)


class ReleaseComplianceTests(unittest.TestCase):
    def read(self, name):
        return (ROOT / name).read_text()

    def test_source_notices_and_original_mark_provenance_exist(self):
        for name in NOTICES + ('brand/README.md',):
            self.assertTrue((ROOT / name).is_file(), name)
        self.assertIn('2015-present Ionic', self.read('THIRD_PARTY_NOTICES.md'))
        mark = ET.parse(ROOT / 'brand/icon.svg').getroot()
        self.assertEqual(mark.attrib['viewBox'], '0 0 1024 1024')
        paths = mark.findall('{http://www.w3.org/2000/svg}path')
        self.assertTrue(paths)
        self.assertTrue(any(p.get('fill-rule') == 'evenodd' for p in paths))
        for path in list((ROOT / 'brand').glob('*.svg')) + list((ROOT / 'web').rglob('*.svg')) + [ROOT / 'web/site/index.html']:
            self.assertNotIn('171.07,767.04', path.read_text(), str(path.relative_to(ROOT)))
            self.assertNotIn('M48 399Q55', path.read_text(), str(path.relative_to(ROOT)))

    def test_png_dimensions(self):
        expected = {
            'mobile/ecoright-mobile/assets/icon.png': (1024, 1024),
            'mobile/ecoright-mobile/assets/adaptive-icon.png': (1024, 1024),
            'mobile/ecoright-mobile/assets/favicon.png': (64, 64),
            'web/assets/apple-touch-icon.png': (180, 180),
            'web/assets/favicon-32.png': (32, 32),
            'docs/store/assets/play-icon-512.png': (512, 512),
            'docs/store/assets/feature-graphic.png': (1024, 500),
            'web/site/assets/hero.png': (1200, 800),
        }
        for name, size in expected.items():
            data = (ROOT / name).read_bytes()
            self.assertEqual(data[:8], b'\x89PNG\r\n\x1a\n', name)
            self.assertEqual(struct.unpack('>II', data[16:24]), size, name)

    def test_web_brand_marks_and_favicon_geometry_match_source(self):
        geometry = ET.parse(ROOT / 'brand/icon.svg').getroot().find('{http://www.w3.org/2000/svg}path').get('d')
        for name in ('web/index.html', 'web/site/index.html', 'web/admin/index.html', 'web/privacy.html'):
            page = BrandingHTML(self.read(name))
            self.assertTrue(page.marks, name)
            self.assertTrue(page.icons, name)
            for mark in page.marks:
                self.assertEqual(mark['d'], geometry, name)
                self.assertEqual(mark['fill-rule'], 'evenodd', name)
        for name in ('web/assets/favicon.svg', 'web/site/assets/favicon.svg', 'web/admin/favicon.svg'):
            mark = ET.parse(ROOT / name).getroot().find('{http://www.w3.org/2000/svg}path')
            self.assertEqual(mark.get('d'), geometry, name)
        consumer = self.read('web/index.html')
        self.assertIn('href="#i-brand"', consumer)
        self.assertNotIn('i-leaf', consumer)
        admin = self.read('web/admin/index.html')
        self.assertEqual(admin.count('href="#a-brand"'), 2)
        self.assertNotIn('class="mark">♻', self.read('web/privacy.html'))

    def test_web_icon_urls_are_content_versioned_and_privacy_is_self_contained(self):
        for name in ('web/index.html', 'web/site/index.html', 'web/admin/index.html', 'web/privacy.html'):
            for icon in BrandingHTML(self.read(name)).icons:
                href = icon['href']
                if name == 'web/privacy.html':
                    # The API serves this page without a static-assets route.
                    if icon['type'] == 'image/png':
                        self.assertTrue(href.startswith('data:image/png;base64,'))
                        self.assertEqual(base64.b64decode(href.split(',', 1)[1]), (ROOT / 'web/assets/favicon-32.png').read_bytes())
                    else:
                        self.assertTrue(href.startswith('data:image/svg+xml,'))
                        svg = ET.fromstring(unquote(href.split(',', 1)[1]))
                        expected = ET.parse(ROOT / 'web/assets/favicon.svg').getroot()
                        self.assertEqual(svg.attrib, expected.attrib)
                        self.assertEqual([(child.tag, child.attrib) for child in svg],
                                         [(child.tag, child.attrib) for child in expected])
                else:
                    url = urlsplit(href)
                    data = ((ROOT / name).parent / url.path).read_bytes()
                    self.assertEqual(parse_qs(url.query).get('v'), [hashlib.sha256(data).hexdigest()[:12]], name)
                if icon.get('type') == 'image/svg+xml':
                    self.assertEqual(icon.get('sizes'), 'any', name)

    def test_web_brand_sync_is_idempotent_and_updates_changed_source(self):
        spec = importlib.util.spec_from_file_location('sync_web_branding', ROOT / 'scripts/sync-web-branding.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        self.assertTrue(module.sync(check=True))
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ('brand/icon.svg', 'web/assets/favicon-32.png', 'web/assets/apple-touch-icon.png') + module.FAVICONS + module.PAGES:
                target = root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / name, target)
            source = root / 'brand/icon.svg'
            source.write_text(source.read_text().replace('M480 208', 'M481 208'))
            before = (root / 'web/index.html').read_bytes()
            self.assertFalse(module.sync(root, check=True))
            self.assertEqual((root / 'web/index.html').read_bytes(), before)
            self.assertTrue(module.sync(root))
            self.assertIn('M481 208', (root / 'web/index.html').read_text())
            self.assertNotEqual((root / 'web/index.html').read_bytes(), before)
            self.assertTrue(module.sync(root, check=True))

    def test_every_custom_runtime_image_keeps_project_notices(self):
        for name in ('Dockerfile', 'deploy/pi/api.Dockerfile', 'deploy/macos/api.Dockerfile',
                     'deploy/vps_docker/Dockerfile'):
            source = self.read(name)
            stages = re.split(r'^FROM ', source, flags=re.M)[1:]
            runtime = [s for s in stages if not re.search(r'AS builder\b', s.splitlines()[0], re.I)]
            for stage in runtime:
                self.assertIn('/usr/share/licenses/ecoright/', stage, name)
                for notice in NOTICES:
                    self.assertIn(notice, stage, f'{name}: {notice}')
        zip_source = self.read('scripts/release-web.sh')
        for notice in NOTICES:
            self.assertIn(notice, zip_source)
        self.assertIn('context: ../..', self.read('deploy/pi/compose.yml'))
        for ignore in ('deploy/pi/api.Dockerfile.dockerignore', 'deploy/macos/api.Dockerfile.dockerignore'):
            for notice in NOTICES:
                self.assertIn('!' + notice, self.read(ignore))

    def test_local_only_template_and_safe_log_contracts(self):
        self.assertRegex(self.read('.env.example'), r'(?m)^LLM_POOL_ENABLED=0$')
        for name in NGINX:
            source = self.read(name)
            match = re.search(r'log_format ecoright_safe ([^;]+);', source)
            self.assertIsNotNone(match, name)
            self.assertNotRegex(match.group(1), r'\$(?:request\b|request_uri|args|query_string|http_)')
            self.assertIn('$uri', match.group(1))
            self.assertIn('access_log /var/log/nginx/access.log ecoright_safe;', source)
            # Adding a second http-level log does not replace nginx's inherited
            # combined log. Every virtual host must override it explicitly.
            for server in source.split('server {')[1:]:
                before_first_location = server.split('location ', 1)[0]
                self.assertIn('access_log /var/log/nginx/access.log ecoright_safe;', before_first_location)
            sensitive = re.search(r'location ~ \^/api/history/\[\^/\]\+/image\$ \{([^}]+)\}', source)
            self.assertIsNotNone(sensitive, name)
            self.assertIn('error_log /dev/null;', sensitive.group(1))
        main = self.read('crates/ecoright-api/src/main.rs')
        self.assertIn('request.uri().path()', main)
        self.assertNotIn('.layer(TraceLayer::new_for_http());', main)

    def test_mobile_brand_surfaces_use_the_generated_asset(self):
        component = self.read('mobile/ecoright-mobile/src/components/BrandMark.tsx')
        self.assertIn("require('../../assets/icon.png')", component)
        for name in ('mobile/ecoright-mobile/src/App.tsx', 'mobile/ecoright-mobile/src/screens/HomeScreen.tsx'):
            source = self.read(name)
            self.assertIn('<BrandMark size=', source, name)
            self.assertNotIn('name="leaf"', source, name)

    def test_mobile_only_imports_the_licensed_icon_family(self):
        for path in (ROOT / 'mobile/ecoright-mobile/src').rglob('*.tsx'):
            self.assertNotRegex(path.read_text(), r"from ['\"]@expo/vector-icons['\"]", str(path))


if __name__ == '__main__':
    unittest.main()
