#!/usr/bin/env python3
"""First-party release versions, Python 3.9+. check/get never write files.

Cargo workspace.package.version is authoritative. set validates every target
before writing, and changes no dependencies or generated native projects.
"""
import argparse
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
MOBILE = 'mobile/ecoright-mobile/'
VERSION = r'(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)'


def one(text, pattern, label):
    matches = list(re.finditer(pattern, text, re.MULTILINE))
    if len(matches) != 1:
        raise ValueError('{}: expected one version field, found {}'.format(label, len(matches)))
    return matches[0]


def valid_version(value):
    if not re.fullmatch(VERSION, value):
        raise ValueError('version must be an unprefixed numeric X.Y.Z release version')
    return value


def android_code(value):
    if type(value) is not int or not 1 <= value <= 2100000000:
        raise ValueError('android versionCode must be an integer in 1..2100000000')
    return value


def authority(root):
    text = (root / 'Cargo.toml').read_text(encoding='utf-8')
    match = one(text, r'^\[workspace\.package\]\s*\n(?:(?!\[)[^\n]*\n)*?version\s*=\s*"([^"]+)"', 'Cargo.toml')
    return valid_version(match.group(1))


def configured_code(root):
    app = json.loads((root / MOBILE / 'app.json').read_text(encoding='utf-8'))
    return android_code(app['expo']['android']['versionCode'])


def targets(root, version, code):
    """Return (path, original text, replacement text, observed versions).

    Parse the complete set first; no file is written if a later target is invalid.
    Only named first-party fields are edited, not every matching version string.
    """
    result = []

    def text_target(path, patterns, repeated_patterns=()):
        text = (root / path).read_text(encoding='utf-8')
        edits, observed = [], []
        matches = [one(text, pattern, path) for pattern in patterns]
        for pattern in repeated_patterns:
            repeated = list(re.finditer(pattern, text, re.MULTILINE))
            if not repeated:
                raise ValueError(path + ': missing repeated source-version markers')
            matches.extend(repeated)
        for match in matches:
            valid_version(match.group(1))
            observed.append(match.group(1))
            edits.append((match.start(1), match.end(1), version))
        updated = text
        for start, end, replacement in sorted(edits, reverse=True):
            updated = updated[:start] + replacement + updated[end:]
        result.append((path, text, updated, observed))

    text_target('Cargo.toml', [r'^\[workspace\.package\]\s*\n(?:(?!\[)[^\n]*\n)*?version\s*=\s*"([^"]+)"'])
    text_target('Cargo.lock', [r'^name = "' + name + r'"\nversion = "([^"]+)"' for name in ('ecoright-api', 'ecoright-eval')])
    for path, fields in (
        (MOBILE + 'app.json', [('expo', 'version')]),
        (MOBILE + 'package.json', [('version',)]),
        (MOBILE + 'package-lock.json', [('version',), ('packages', '', 'version')]),
        ('web/site/assets/releases.json', [('version',)]),
    ):
        text = (root / path).read_text(encoding='utf-8')
        data = json.loads(text)
        observed = []
        for keys in fields:
            parent = data
            for key in keys[:-1]:
                parent = parent[key]
            observed.append(valid_version(parent[keys[-1]]))
            parent[keys[-1]] = version
        if path.endswith('/app.json'):
            android_code(data['expo']['android']['versionCode'])
            data['expo']['android']['versionCode'] = code
        if path == 'web/site/assets/releases.json':
            if 'android' not in data or 'ios' not in data:
                raise ValueError(path + ': missing android/ios release entries')
            for platform in ('android', 'ios'):
                entry = data[platform]
                if entry is not None and (not isinstance(entry, dict) or entry.get('version') != observed[0]):
                    raise ValueError(path + ': inconsistent ' + platform + ' release metadata')
            # A new source version must never relabel old binaries as new ones.
            if observed[0] != version:
                data['android'] = None
                data['ios'] = None
        updated = json.dumps(data, indent=2, ensure_ascii=False) + '\n'
        result.append((path, text, updated, observed))
    text_target('web/assets/app.js', [r"^[ \t]*const VERSION = '([^']+)';"])
    text_target('web/index.html', [r'<span\s+id="appVersion">([^<]+)</span>'])
    text_target('web/site/index.html',
                [r'<meta\s+name="ecoright-version"\s+content="([^"]+)"\s*/?>'],
                [r'<span\b[^>]*\bdata-source-version(?=[\s=>])[^>]*>([^<]+)</span>'])
    text_target('README.md', [r'^Version: v([^\s]+)\s*$'])
    return result


def check_native(root, version, code):
    path = root / MOBILE / 'android/app/build.gradle'
    text = path.read_text(encoding='utf-8')
    name = one(text, r'^\s*versionName\s+[\'"]([^\'"]+)[\'"]\s*$', str(path)).group(1)
    number = one(text, r'^\s*versionCode\s+(\d+)\s*$', str(path)).group(1)
    if name != version or int(number) != code:
        raise ValueError('generated Android versions {}/{} != {}/{}; run prebuild (omit --no-prebuild)'.format(name, number, version, code))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=ROOT, help='source root (fixtures / exported trees)')
    sub = parser.add_subparsers(dest='command', required=True)
    get = sub.add_parser('get', help='print one authoritative value; never write')
    get.add_argument('--field', choices=('version', 'android-code'), default='version')
    check = sub.add_parser('check', help='read-only first-party version consistency check')
    check.add_argument('--android-native', action='store_true', help='also require existing generated Gradle versions')
    change = sub.add_parser('set', help='explicitly synchronize all tracked first-party version fields')
    change.add_argument('version')
    change.add_argument('--android-code', type=int, help='explicit Android build number; otherwise preserve it')
    args = parser.parse_args(argv)
    try:
        version = authority(args.root)
        if args.command == 'get':
            print(version if args.field == 'version' else configured_code(args.root))
            return 0
        code = configured_code(args.root)
        desired = valid_version(args.version) if args.command == 'set' else version
        if args.command == 'set' and args.android_code is not None:
            code = android_code(args.android_code)
        changes = targets(args.root, desired, code)
        if args.command == 'check':
            mismatches = [path + ': ' + ', '.join(values) for path, _, _, values in changes if any(value != version for value in values)]
            if mismatches:
                raise ValueError('version drift (workspace {}):\n{}'.format(version, '\n'.join(mismatches)))
            if args.android_native:
                check_native(args.root, version, code)
            print('versions consistent: {} (Android {})'.format(version, code))
        else:
            # Every target was parsed above before the first write. Do not generate
            # native folders, reset EAS remote build numbers or invoke build tools.
            for path, original, updated, _ in changes:
                if original != updated:
                    (args.root / path).write_text(updated, encoding='utf-8')
            print('synchronized {} (Android {}); regenerate native projects before building'.format(desired, code))
        return 0
    except (OSError, ValueError, KeyError, TypeError) as error:
        print('error: {}'.format(error), file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
