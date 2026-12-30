#!/usr/bin/env python3
"""Verify a mobile artifact, stage it for VPS downloads, and update releases.json.

The artifact is inspected from its real metadata; the filename is never trusted
as version evidence. This script never prints credentials and only writes to the
download volume and the source-controlled release manifest.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
MOBILE = 'mobile/ecoright-mobile/'
RELEASES = 'web/site/assets/releases.json'
VOLUME = 'deploy/vps_docker/downloads'


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _version_tool(root):
    return _load('ecoright_project_version', root / 'scripts/project-version.py')


def _artifact_tool(root):
    return _load('ecoright_mobile_artifact', root / 'scripts/check-mobile-artifact.py')


def _atomic_write(path, data, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(prefix='.' + path.name + '.', dir=str(path.parent))
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.chmod(temporary, mode)
        os.replace(temporary, path)
    except BaseException:
        try:
            os.unlink(temporary)
        except FileNotFoundError:
            pass
        raise


def _file_sha256(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def _manifest_entry(metadata):
    entry = {
        'version': metadata['version'],
        'build': metadata['build'],
        'file': metadata['file'],
        'bytes': metadata['bytes'],
        'sha256': metadata['sha256'],
    }
    if metadata['platform'] == 'ios':
        entry['distribution'] = metadata['distribution']
        entry['installation'] = metadata['installation']
    return entry


def stage(root, artifact, expected_build=None, expected_package=None, aapt=None,
          bundletool=None, distribution='unknown', replace=False):
    """Verify and stage one APK/IPA; return (metadata, manifest_entry, staged_path)."""
    root = Path(root).resolve()
    artifact = Path(artifact)
    if not artifact.is_file() or artifact.is_symlink():
        raise ValueError('artifact must be a regular file (no symlinks): {}'.format(artifact))
    suffix = artifact.suffix.lower()
    if suffix not in ('.apk', '.ipa'):
        raise ValueError('release staging accepts .apk or .ipa artifacts only')
    if suffix == '.ipa' and distribution not in ('ad-hoc', 'development'):
        raise ValueError('website IPA staging requires --distribution ad-hoc or development')

    version_tool = _version_tool(root)
    artifact_tool = _artifact_tool(root)
    version = version_tool.authority(root)
    code = version_tool.configured_code(root)
    if suffix == '.apk' and expected_build is None:
        expected_build = str(code)
    app = json.loads((root / MOBILE / 'app.json').read_text(encoding='utf-8'))['expo']
    if expected_package is None:
        expected_package = app['ios']['bundleIdentifier'] if suffix == '.ipa' else app['android']['package']

    metadata = artifact_tool.inspect(
        artifact.resolve(), version, expected_build, expected_package,
        aapt, bundletool, distribution,
    )
    platform = metadata['platform']
    extension = '.ipa' if platform == 'ios' else '.apk'
    filename = 'ecoright-{}-{}{}'.format(version, metadata['build'], extension)
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]*', filename):
        raise ValueError('invalid generated artifact filename')
    metadata['file'] = filename
    entry = _manifest_entry(metadata)

    manifest_path = root / RELEASES
    if not manifest_path.is_file():
        raise ValueError('missing release manifest: {}'.format(manifest_path))
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    if not isinstance(manifest, dict) or manifest.get('version') != version:
        raise ValueError('release manifest version does not match workspace version {}'.format(version))
    if 'android' not in manifest or 'ios' not in manifest:
        raise ValueError('release manifest must contain android and ios entries')

    volume = root / VOLUME
    if volume.is_symlink():
        raise ValueError('download volume must not be a symlink: {}'.format(volume))
    volume.mkdir(parents=True, exist_ok=True)
    if not volume.is_dir():
        raise ValueError('download volume is not a directory: {}'.format(volume))
    # The web image runs nginx as UID/GID 101 and must traverse the public volume.
    os.chmod(volume, 0o755)
    staged = volume / filename
    if staged.exists() and (staged.is_symlink() or not staged.is_file()):
        raise ValueError('download destination is not a regular file: {}'.format(staged))
    if staged.exists():
        if _file_sha256(staged) != metadata['sha256'] or staged.stat().st_size != metadata['bytes']:
            if not replace:
                raise ValueError(
                    'a different file already exists at {}; verify it and pass --replace only to overwrite'.format(staged)
                )
            _copy_atomic(artifact, staged)
    else:
        _copy_atomic(artifact, staged)
    os.chmod(staged, 0o644)

    _atomic_write(Path(str(staged) + '.metadata.json'),
                  (json.dumps(metadata, indent=2, ensure_ascii=False) + '\n').encode('utf-8'))
    _atomic_write(Path(str(staged) + '.sha256'),
                  '{}  {}\n'.format(metadata['sha256'], filename).encode('utf-8'))

    manifest[platform] = entry
    _atomic_write(manifest_path, (json.dumps(manifest, indent=2, ensure_ascii=False) + '\n').encode('utf-8'))
    return metadata, entry, staged


def _copy_atomic(source, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(prefix='.' + destination.name + '.', dir=str(destination.parent))
    try:
        with os.fdopen(fd, 'wb') as output, source.open('rb') as input_stream:
            shutil.copyfileobj(input_stream, output, 1024 * 1024)
            output.flush()
            os.fsync(output.fileno())
        os.chmod(temporary, 0o644)
        os.replace(temporary, destination)
    except BaseException:
        try:
            os.unlink(temporary)
        except FileNotFoundError:
            pass
        raise


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('artifact', type=Path)
    parser.add_argument('--root', type=Path, default=ROOT)
    parser.add_argument('--expected-build', help='Android defaults to app.json versionCode; iOS uses the IPA value')
    parser.add_argument('--expected-package', help='defaults to the first-party package/bundle identifier')
    parser.add_argument('--aapt', help='Android aapt/aapt2 path')
    parser.add_argument('--bundletool', help='bundletool jar for AAB (not accepted for website staging)')
    parser.add_argument('--distribution', choices=('unknown', 'store', 'ad-hoc', 'development', 'enterprise'),
                        default='unknown', help='declared IPA distribution; website staging requires ad-hoc/development')
    parser.add_argument('--replace', action='store_true', help='replace an existing different file at the target name')
    parser.add_argument('--json', action='store_true', help='print staged metadata as JSON')
    args = parser.parse_args(argv)
    try:
        metadata, _, staged = stage(
            args.root, args.artifact, args.expected_build, args.expected_package,
            args.aapt, args.bundletool, args.distribution, args.replace,
        )
        if args.json:
            print(json.dumps(metadata, indent=2, ensure_ascii=False))
        else:
            print('Staged {} (version {}, build {}, {} bytes)'.format(
                staged, metadata['version'], metadata['build'], metadata['bytes']))
            print('SHA-256 {}'.format(metadata['sha256']))
            print('Updated {}; signing/provisioning still require independent verification.'.format(RELEASES))
        return 0
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError) as error:
        print('error: {}'.format(error), file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
