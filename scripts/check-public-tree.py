#!/usr/bin/env python3
"""Validate the EcoRight release contract, separately from the generic source guard.

Run on an export, not the private checkout. This checks release inputs and local
Markdown links without network access; it does not replace credential scanning,
version synchronization checks, builds, or artifact verification. The exporter
and initializer opt in with --release-contract so minimal safety fixtures remain
independent of EcoRight's full release layout.
"""
import argparse
from html import unescape
from html.parser import HTMLParser
from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

REQUIRED = (
    '.github/workflows/ci.yml', '.github/pull_request_template.md',
    '.github/ISSUE_TEMPLATE/config.yml', '.github/ISSUE_TEMPLATE/bug_report.yml',
    '.github/ISSUE_TEMPLATE/feature_request.yml',
    'README.md', '.gitignore', '.gitattributes', 'Cargo.toml', 'Cargo.lock', 'LICENSE-MIT', 'LICENSE-APACHE',
    'LICENSE-CONTENT', 'THIRD_PARTY_NOTICES.md', 'TRADEMARKS.md',
    'crates/ecoright-api/Cargo.toml', 'crates/ecoright-api/src/main.rs',
    'crates/ecoright-eval/Cargo.toml', 'crates/ecoright-eval/src/main.rs',
    'web/index.html', 'web/assets/app.js', 'web/assets/app.css',
    'web/admin/index.html', 'web/site/index.html', 'web/site/assets/releases.json',
    'mobile/ecoright-mobile/app.json', 'mobile/ecoright-mobile/package.json',
    'mobile/ecoright-mobile/package-lock.json', 'mobile/ecoright-mobile/src/App.tsx',
    'mobile/ecoright-mobile/app.config.js', 'mobile/ecoright-mobile/eas.json',
    'config.yaml', 'rules/guidance.md',
    'scripts/build-public.sh', 'scripts/project-version.py', 'scripts/android-build.sh',
    'scripts/release-web.sh', 'scripts/check-mobile-artifact.py', 'scripts/test-site-release.mjs',
    'scripts/check-public-source.py',
    'scripts/check-public-tree.py', 'scripts/export-public-source.py',
    'scripts/init-public-repository.py', 'scripts/test-public-source.py',
    'scripts/test-public-tree.py', 'deploy/vps_docker/compose.yml',
    'deploy/vps_docker/Dockerfile', 'deploy/vps_docker/deploy.sh',
    'docs/BUILD.md', 'docs/OPEN_SOURCE_RELEASE.md', 'docs/RELEASE_CHECKLIST.md',
    'docs/assets/screenshots/ecoright-mobile-result.jpg',
    'docs/assets/screenshots/ecoright-web-result.jpg',
)
# Finite retired private names, not a blanket ban on versions/dependencies/schema.
PRIVATE_TAGS = frozenset(['v1.0.0', 'v1.1.0'] +
                         [f'v1.2.{patch}' for patch in range(10)] +
                         ['v1.3.0', 'v1.4.0', 'v1.5.0', 'v1.5.1'])
PRIVATE_PATHS = frozenset({
    'docs/OPEN_SOURCE_REMEDIATION.md', 'docs/DESIGN.md', 'mobile/CHANGELOG.md',
    'scripts/archive-snapshot.sh',
})
FENCES = re.compile(r'^\s*(`{3,}|~{3,}).*$')
INLINE_LINK = re.compile(r'!?\[[^\]\n]*\]\(\s*(<[^>\n]*>|(?:[^\s()]|\([^()\n]*\))+)(?:\s+[\'\"][^\n]*?[\'\"])?\s*\)')
REFERENCE = re.compile(r'^\s{0,3}\[([^\]\n]+)\]:\s*(<[^>\n]+>|\S+)', re.M)
REFERENCE_USE = re.compile(r'!?\[([^\]\n]+)\]\[([^\]\n]*)\]')


class HTMLLinks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links = []
        self.anchors = set()

    def handle_starttag(self, tag, attrs):
        for name, value in attrs:
            if value is None:
                continue
            if name in ('href', 'src'):
                self.links.append(value)
            if name == 'id' or tag == 'a' and name == 'name':
                self.anchors.add(value)


def without_fences(text):
    lines = []
    fence = None
    for line in text.splitlines():
        match = FENCES.match(line)
        if match:
            marker = match[1]
            if fence is None:
                fence = marker
            elif marker[0] == fence[0] and len(marker) >= len(fence):
                fence = None
            lines.append('')
        else:
            lines.append(line if fence is None else '')
    return '\n'.join(lines)


def anchors(path):
    text = path.read_text(encoding='utf-8')
    html = HTMLLinks()
    html.feed(text)
    result = html.anchors
    counts = {}
    if path.suffix.lower() == '.md':
        for line in without_fences(text).splitlines():
            match = re.match(r'^\s{0,3}#{1,6}\s+(.+?)\s*#*\s*$', line)
            if not match:
                continue
            heading = re.sub(r'!?\[([^\]]+)\]\([^)]*\)', r'\1', match[1])
            heading = re.sub(r'<[^>]+>', '', unescape(heading)).lower()
            slug = ''.join(c for c in heading if c.isalnum() or c in '_- ')
            slug = slug.replace(' ', '-')
            count = counts.get(slug, 0)
            counts[slug] = count + 1
            result.add(f'{slug}-{count}' if count else slug)
    return result


def workspace_version(root):
    cargo = root / 'Cargo.toml'
    if not cargo.is_file():
        return None
    section = re.search(r'^\[workspace\.package\]\s*\n(.*?)(?=^\[|\Z)',
                        cargo.read_text(encoding='utf-8'), re.M | re.S)
    version = re.search(r'^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.+-]+)?)"',
                        section[1], re.M) if section else None
    return version[1] if version else None


def public_release(root, tag):
    """A formerly private version can be reached again by real public releases."""
    if root is None:
        return False
    version = workspace_version(root)
    if not version:
        return False
    current = tuple(int(part) for part in version.split('-')[0].split('+')[0].split('.'))
    retired = tuple(int(part) for part in tag.removeprefix('v').split('.'))
    if current < retired or current == retired and '-' in version.split('+')[0]:
        return False
    record = root / 'docs/release' / tag / 'README.md'
    return record.is_file() and not record.is_symlink()


def private_path(relative, root=None):
    parts = relative.parts
    return (bool(parts) and parts[0] in {'internal', 'openspec'}
            or relative.as_posix() in PRIVATE_PATHS
            or len(parts) >= 3 and parts[:2] == ('docs', 'release')
            and parts[2] in PRIVATE_TAGS and not public_release(root, parts[2]))


def link_issues(root, document, link):
    link = unescape(link.strip('<>'))
    try:
        url = urlsplit(link)
    except ValueError:
        yield f'{document}: malformed document link'
        return
    decoded = unquote(url.path)
    parts = Path(decoded).parts
    if url.netloc:
        # Only our own repository's retired references are private; third-party
        # release links, tool versions and dependency versions are legitimate.
        if (url.hostname in {'github.com', 'raw.githubusercontent.com'} and len(parts) >= 3
                and parts[1:3] == ('HossenCai', 'EcoRight')):
            repository_path = Path()
            if url.hostname == 'raw.githubusercontent.com':
                repository_path = Path(*parts[4:])
            elif len(parts) > 4 and parts[3] in {'tree', 'blob', 'raw'}:
                repository_path = Path(*parts[5:])
            if (any(part in PRIVATE_TAGS and not public_release(root, part) for part in parts[3:])
                    or 'internal' in parts[3:] or private_path(repository_path, root)):
                yield f'{document}: link points to retired private repository material'
        return
    if url.scheme:
        return
    candidate = root / decoded.lstrip('/') if decoded.startswith('/') else root / document.parent / decoded
    if not decoded:
        candidate = root / document
    target = candidate.resolve()
    if not target.is_relative_to(root):
        yield f'{document}: relative document link escapes the public tree'
        return
    relative = target.relative_to(root)
    if private_path(relative, root):
        yield f'{document}: link points to internal/retired material: {relative}'
    elif not target.exists():
        yield f'{document}: broken relative document link: {relative}'
    elif url.fragment and target.is_file() and target.suffix.lower() in {'.md', '.html'}:
        if unquote(url.fragment) not in anchors(target):
            yield f'{document}: missing document anchor: {relative}#{url.fragment}'


def document_issues(root, relative):
    text = without_fences((root / relative).read_text(encoding='utf-8'))
    references = {match[1].casefold().strip(): match[2] for match in REFERENCE.finditer(text)}
    links = [match[1] for match in INLINE_LINK.finditer(text)] + list(references.values())
    for match in REFERENCE_USE.finditer(text):
        name = (match[2] or match[1]).casefold().strip()
        if name not in references:
            yield f'{relative}: undefined Markdown link reference: {name}'
    html = HTMLLinks()
    html.feed(text)
    links.extend(html.links)
    # Autolinks and bare first-party URLs must not bypass the retired-tag rule.
    links.extend(re.findall(r'https?://github\.com/HossenCai/EcoRight/[^\s<>`"\)]+', text))
    for link in dict.fromkeys(links):
        yield from link_issues(root, relative, link)


def issues(root):
    for name in REQUIRED:
        path = root / name
        if not path.is_file() or path.is_symlink():
            yield f'{name}: required public release input is missing or not a regular file'
    version = workspace_version(root)
    if not version:
        yield 'Cargo.toml: cannot read authoritative workspace.package.version'
    else:
        for name in ('README.md', 'VPS_UPGRADE.md'):
            path = Path('docs/release') / f'v{version}' / name
            if not (root / path).is_file():
                yield f'{path}: missing current public release document'
    for path in sorted(root.rglob('*')):
        relative = path.relative_to(root)
        if '.git' in relative.parts:
            continue
        if private_path(relative, root):
            yield f'{relative}: internal/retired material in public tree'
        if path.is_symlink():
            yield f'{relative}: symlink in public tree'
        elif path.is_file() and path.suffix.lower() == '.md' and not private_path(relative, root):
            yield from document_issues(root, relative)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--directory', type=Path, required=True, help='clean exported source directory')
    args = parser.parse_args()
    root = args.directory.absolute()
    if not root.is_dir() or root.resolve() != root:
        parser.error('directory must be an existing, resolved directory (no symlinks)')
    findings = list(issues(root))
    for finding in findings:
        print(finding, file=sys.stderr)
    if findings:
        print(f'FAIL: {len(findings)} public-tree findings', file=sys.stderr)
        return 1
    print('PASS: EcoRight release inputs, GitHub workflow and templates, public documents and local links')
    return 0


if __name__ == '__main__':
    sys.exit(main())
