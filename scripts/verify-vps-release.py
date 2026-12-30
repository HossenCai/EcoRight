#!/usr/bin/env python3
"""Verify a deployed VPS release through the local nginx/API endpoints.

Checks the backend version, website version, release manifest, local download
files and HTTP Content-Length. It reads secrets only to send the admin header and
never prints them.
"""
import argparse
import hashlib
import http.client
import json
from pathlib import Path
import re
import sys
from urllib.parse import quote

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
DEPLOY = 'deploy/vps_docker'
VOLUME = 'deploy/vps_docker/downloads'
SITE_HOST = 'ecoright.net'


def _load(name, path):
    import importlib.util
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def request(port, method, path, headers=None, limit=2 * 1024 * 1024):
    connection = http.client.HTTPConnection('127.0.0.1', port, timeout=15)
    try:
        connection.request(method, path, headers=headers or {})
        response = connection.getresponse()
        body = response.read(limit + 1)
        if len(body) > limit:
            raise ValueError('response for {} exceeds {} bytes'.format(path, limit))
        headers = {key.lower(): value for key, value in response.getheaders()}
        return response.status, headers, body
    finally:
        connection.close()


def manifest_issues(manifest, version):
    issues = []
    if not isinstance(manifest, dict) or manifest.get('version') != version:
        return ['releases.json version does not match {}'.format(version)]
    for platform in ('android', 'ios'):
        if platform not in manifest:
            issues.append('releases.json missing {} entry'.format(platform))
            continue
        entry = manifest[platform]
        if entry is None:
            continue
        extension = '.apk' if platform == 'android' else '.ipa'
        if not isinstance(entry, dict):
            issues.append('releases.json {} entry is not an object'.format(platform))
            continue
        file_name = entry.get('file')
        if (not isinstance(file_name, str) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]*', file_name)
                or not file_name.startswith('ecoright-{}-'.format(version)) or not file_name.endswith(extension)):
            issues.append('releases.json {} filename is invalid'.format(platform))
        if entry.get('version') != version:
            issues.append('releases.json {} version mismatch'.format(platform))
        if not re.fullmatch(r'[0-9]+(?:\.[0-9]+)*', str(entry.get('build', ''))) or not any(
                int(part) for part in str(entry.get('build', '')).split('.')):
            issues.append('releases.json {} build is invalid'.format(platform))
        if not isinstance(entry.get('bytes'), int) or entry['bytes'] <= 0:
            issues.append('releases.json {} bytes is invalid'.format(platform))
        if not re.fullmatch(r'[a-f0-9]{64}', str(entry.get('sha256', ''))):
            issues.append('releases.json {} sha256 is invalid'.format(platform))
        if platform == 'ios' and (entry.get('distribution') not in ('ad-hoc', 'development')
                                  or not isinstance(entry.get('installation'), str)
                                  or not entry['installation'].strip()):
            issues.append('releases.json ios distribution/installation is invalid')
    return issues


def _sha256(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def verify(root, mode='edge'):
    root = Path(root).resolve()
    deploy = root / DEPLOY
    config_tool = _load('ecoright_deploy_config', root / 'scripts/check-deploy-config.py')
    version_tool = _load('ecoright_project_version', root / 'scripts/project-version.py')
    version = version_tool.authority(root)
    env, errors = config_tool.parse_env(deploy / '.env')
    api, api_errors = config_tool.parse_env(deploy / '.api.env')
    errors.extend(api_errors)
    if errors:
        raise ValueError('; '.join(errors))
    api_port = int(env.get('API_PORT', '3006'))
    web_port = int(env.get('WEB_PORT', '8086'))
    token = api.get('ADMIN_TOKEN', '')
    if not token:
        raise ValueError('.api.env ADMIN_TOKEN is missing')

    status, _, _ = request(api_port, 'GET', '/health')
    if status != 200:
        raise ValueError('API /health returned {}'.format(status))
    status, _, body = request(api_port, 'GET', '/api/admin/system', {'X-Admin-Token': token})
    if status != 200:
        raise ValueError('API /api/admin/system returned {}'.format(status))
    system = json.loads(body.decode('utf-8'))
    if system.get('version') != version:
        raise ValueError('backend version {!r} != {}'.format(system.get('version'), version))

    status, _, body = request(web_port, 'GET', '/nginx-health')
    if status != 200:
        raise ValueError('Web /nginx-health returned {}'.format(status))
    site_headers = {'Host': SITE_HOST}
    status, _, body = request(web_port, 'GET', '/', site_headers)
    if status != 200:
        raise ValueError('website / returned {}'.format(status))
    html = body.decode('utf-8', errors='replace')
    match = re.search(r'<meta\s+name="ecoright-version"\s+content="([^"]+)"', html)
    if not match or match.group(1) != version:
        raise ValueError('website version does not match {}'.format(version))
    status, _, body = request(web_port, 'GET', '/assets/releases.json', site_headers)
    if status != 200:
        raise ValueError('website releases.json returned {}'.format(status))
    manifest = json.loads(body.decode('utf-8'))
    issues = manifest_issues(manifest, version)
    if issues:
        raise ValueError('; '.join(issues))
    for platform in ('android', 'ios'):
        entry = manifest[platform]
        if entry is None:
            print('{}: disabled (no verified artifact)'.format(platform))
            continue
        file_name = entry['file']
        local = deploy / 'downloads' / file_name
        if not local.is_file() or local.is_symlink():
            raise ValueError('download file missing from deployment volume: {}'.format(file_name))
        if local.stat().st_size != entry['bytes'] or _sha256(local) != entry['sha256']:
            raise ValueError('download file metadata/hash mismatch: {}'.format(file_name))
        status, headers, _ = request(web_port, 'HEAD', '/download/' + quote(file_name), site_headers)
        if status != 200:
            raise ValueError('website download HEAD returned {} for {}'.format(status, file_name))
        length = headers.get('content-length')
        if length is not None and length != str(entry['bytes']):
            raise ValueError('website download Content-Length mismatch for {}'.format(file_name))
        print('{}: available {} ({} bytes)'.format(platform, file_name, entry['bytes']))
    print('PASS: VPS release verified at version {} ({})'.format(version, mode))
    return True


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=ROOT)
    parser.add_argument('--mode', choices=('edge', 'tunnel', 'api'), default='edge')
    args = parser.parse_args(argv)
    try:
        verify(args.root, args.mode)
        return 0
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError, http.client.HTTPException) as error:
        print('error: {}'.format(error), file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
