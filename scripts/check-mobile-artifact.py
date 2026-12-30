#!/usr/bin/env python3
"""Read actual APK/AAB/IPA metadata and SHA-256; never infer versions from names.

APK needs Android SDK aapt/aapt2; AAB needs BUNDLETOOL_JAR + Java. IPA metadata
is read directly from the archive. Metadata/hash verification is NOT signature,
provisioning, store approval, or universal device installation verification.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
ANDROID_NS = '{http://schemas.android.com/apk/res/android}'
INSTALLATION = {
    'unknown': 'Distribution and provisioning are not verified; this IPA is not a universal iPhone installer.',
    'store': 'Upload through App Store Connect; install only after App Store approval or via authorized TestFlight distribution.',
    'ad-hoc': 'Requires valid ad-hoc signing and an eligible device registered in the provisioning profile.',
    'development': 'Requires development signing, a registered device, and the applicable Apple development permissions.',
    'enterprise': 'Only eligible members of the signing organization may install under its enterprise distribution policy.',
}


def run(command):
    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if result.returncode:
        raise ValueError('metadata reader failed: {}\n{}'.format(command[0], result.stderr.strip()))
    return result.stdout


def aapt_path(explicit=None):
    if explicit:
        return explicit
    for name in ('aapt', 'aapt2'):
        found = shutil.which(name)
        if found:
            return found
    sdk = Path(os.environ.get('ANDROID_HOME') or os.environ.get('ANDROID_SDK_ROOT') or str(Path.home() / 'Library/Android/sdk'))
    candidates = list(sdk.glob('build-tools/*/aapt')) + list(sdk.glob('build-tools/*/aapt2'))
    if candidates:
        # SDK paths may contain preview labels; prefer the highest numeric release.
        return str(max(candidates, key=lambda p: tuple(int(n) for n in re.findall(r'\d+', p.parent.name))))
    raise ValueError('APK metadata requires Android SDK aapt/aapt2 (set ANDROID_HOME or --aapt)')


def apk_metadata(path, aapt=None):
    output = run([aapt_path(aapt), 'dump', 'badging', str(path)])
    lines = [line for line in output.splitlines() if line.startswith('package: ')]
    if len(lines) != 1:
        raise ValueError('aapt did not report exactly one package')
    values = dict(re.findall(r"(\w+)='([^']*)'", lines[0]))
    return values['versionName'], values['versionCode'], values['name']


def aab_metadata(path, jar=None):
    jar = jar or os.environ.get('BUNDLETOOL_JAR')
    if not jar:
        candidates = list((Path.home() / '.bundletool').glob('bundletool-all-*.jar'))
        if candidates:
            jar = str(max(candidates, key=lambda p: tuple(int(n) for n in re.findall(r'\d+', p.name))))
    if not jar or not Path(jar).is_file():
        raise ValueError('AAB metadata requires --bundletool /path/to/bundletool.jar or BUNDLETOOL_JAR')
    java_home = os.environ.get('JAVA_HOME')
    java = str(Path(java_home) / 'bin/java') if java_home else 'java'
    output = run([java, '-jar', jar, 'dump', 'manifest', '--bundle=' + str(path), '--module=base'])
    manifest = ET.fromstring(output)
    return manifest.attrib[ANDROID_NS + 'versionName'], manifest.attrib[ANDROID_NS + 'versionCode'], manifest.attrib['package']


def ipa_metadata(path):
    with zipfile.ZipFile(path) as archive:
        entries = [entry for entry in archive.infolist() if re.fullmatch(r'Payload/[^/]+\.app/Info\.plist', entry.filename)]
        if len(entries) != 1 or entries[0].file_size > 4 * 1024 * 1024:
            raise ValueError('IPA must contain exactly one bounded Payload/*.app/Info.plist')
        info = plistlib.loads(archive.read(entries[0]))
    return info['CFBundleShortVersionString'], info['CFBundleVersion'], info['CFBundleIdentifier']


def inspect(path, expected_version, expected_build=None, expected_package=None, aapt=None, bundletool=None, distribution='unknown'):
    suffix = path.suffix.lower()
    if suffix == '.apk':
        version, build, package = apk_metadata(path, aapt)
        platform = 'android'
    elif suffix == '.aab':
        version, build, package = aab_metadata(path, bundletool)
        platform = 'android'
    elif suffix == '.ipa':
        version, build, package = ipa_metadata(path)
        platform = 'ios'
    else:
        raise ValueError('expected an .apk, .aab or .ipa file (Expo JS export is not an IPA)')
    if not isinstance(version, str) or version != expected_version:
        raise ValueError('actual artifact version {!r} != expected {}'.format(version, expected_version))
    if not isinstance(build, str) or not re.fullmatch(r'[0-9]+(?:\.[0-9]+){0,2}', build) or not any(int(n) for n in build.split('.')):
        raise ValueError('artifact must contain an independent, positive build number')
    if platform == 'android' and (not build.isdigit() or not 1 <= int(build) <= 2100000000):
        raise ValueError('invalid Android versionCode')
    if expected_build is not None and build != str(expected_build):
        raise ValueError('actual artifact build {} != expected {}'.format(build, expected_build))
    if not isinstance(package, str) or not package or (expected_package and package != expected_package):
        raise ValueError('unexpected package identifier: {!r}'.format(package))
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]*', path.name):
        raise ValueError('artifact basename must use only letters, digits, dot, underscore and hyphen')
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    result = dict(version=version, build=build, file=path.name, bytes=path.stat().st_size,
                  sha256=digest.hexdigest(), platform=platform, package=package, signing_verified=False)
    if platform == 'ios':
        result.update(distribution=distribution, installation=INSTALLATION[distribution])
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('artifact', type=Path)
    parser.add_argument('--expected-version', help='defaults to Cargo workspace version')
    parser.add_argument('--expected-build', help='Android defaults to app.json; iOS never guesses EAS remote build')
    parser.add_argument('--expected-package', help='defaults to first-party application identifier')
    parser.add_argument('--sha256', help='also compare against an independently recorded SHA-256')
    parser.add_argument('--aapt')
    parser.add_argument('--bundletool')
    parser.add_argument('--distribution', choices=tuple(INSTALLATION), default='unknown', help='declared IPA distribution, NOT verified signing')
    parser.add_argument('--json', action='store_true', help='emit release-manifest-compatible metadata to stdout')
    parser.add_argument('--write-sidecars', action='store_true', help='explicitly write FILE.metadata.json and FILE.sha256')
    args = parser.parse_args(argv)
    try:
        version = args.expected_version
        if version is None:
            version = run([sys.executable, '-B', str(ROOT / 'scripts/project-version.py'), 'get']).strip()
        app = json.loads((ROOT / 'mobile/ecoright-mobile/app.json').read_text(encoding='utf-8'))['expo']
        platform = 'ios' if args.artifact.suffix.lower() == '.ipa' else 'android'
        build = args.expected_build
        if build is None and platform == 'android':
            build = str(app['android']['versionCode'])
        package = args.expected_package or app[platform]['bundleIdentifier' if platform == 'ios' else 'package']
        metadata = inspect(args.artifact.resolve(), version, build, package, args.aapt, args.bundletool, args.distribution)
        if args.sha256 and (not re.fullmatch(r'[0-9a-fA-F]{64}', args.sha256) or metadata['sha256'] != args.sha256.lower()):
            raise ValueError('artifact SHA-256 mismatch')
        serialized = json.dumps(metadata, indent=2, ensure_ascii=False) + '\n'
        if args.write_sidecars:
            Path(str(args.artifact) + '.metadata.json').write_text(serialized, encoding='utf-8')
            Path(str(args.artifact) + '.sha256').write_text('{}  {}\n'.format(metadata['sha256'], args.artifact.name), encoding='utf-8')
        if args.json:
            print(serialized, end='')
        else:
            print('{}: version {}, build {}, {} bytes\nSHA-256 {}'.format(metadata['file'], metadata['version'], metadata['build'], metadata['bytes'], metadata['sha256']))
            print('Metadata verified only; signing/provisioning not verified.')
        return 0
    except (OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile, ET.ParseError, plistlib.InvalidFileException) as error:
        print('error: {}'.format(error), file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
