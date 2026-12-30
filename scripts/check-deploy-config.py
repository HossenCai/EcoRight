#!/usr/bin/env python3
"""Validate VPS Docker deployment env files without printing secrets.

Catches the mistakes that otherwise leave an API container unhealthy or make a
download silently unavailable: malformed lines, duplicate keys, invalid ports,
gapped LLM endpoint numbering, missing KEY_ENV targets and malformed URLs.
"""
import argparse
from pathlib import Path
import re
import sys
from urllib.parse import urlsplit

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
DEPLOY = 'deploy/vps_docker'
TRUE = {'1', 'true', 'yes', 'on'}
FALSE = {'0', 'false', 'no', 'off'}
PROVIDERS = {'mock', 'openai', 'anthropic', 'google'}


def parse_env(path):
    """Parse Compose-style KEY=VALUE lines; return (values, errors)."""
    errors = []
    values = {}
    if path.is_symlink() or not path.is_file():
        return values, ['{}: must be a regular file'.format(path.name)]
    try:
        text = path.read_text(encoding='utf-8-sig')
    except (OSError, UnicodeError) as error:
        return values, ['{}: cannot read UTF-8 file: {}'.format(path.name, error)]
    if '\x00' in text:
        return values, ['{}: contains a NUL byte'.format(path.name)]
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith('#'):
            continue
        if line.startswith('export '):
            errors.append('{}:{}: remove the "export " prefix; Compose env_file uses KEY=VALUE'.format(path.name, number))
            continue
        if '=' not in line:
            errors.append('{}:{}: malformed line (expected KEY=VALUE)'.format(path.name, number))
            continue
        key, value = line.split('=', 1)
        key = key.strip()
        value = value.strip()
        if not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*', key):
            errors.append('{}:{}: invalid variable name'.format(path.name, number))
            continue
        if key in values:
            errors.append('{}:{}: duplicate variable {}'.format(path.name, number, key))
            continue
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "'\"":
            value = value[1:-1]
        if any(ord(char) < 32 for char in value):
            errors.append('{}:{}: control character in {}'.format(path.name, number, key))
            continue
        values[key] = value
    return values, errors


def valid_url(value):
    if not value:
        return False
    try:
        parsed = urlsplit(value)
    except ValueError:
        return False
    return (parsed.scheme in ('http', 'https') and bool(parsed.hostname)
            and parsed.username is None and parsed.password is None and not parsed.query
            and not parsed.fragment)


def validate(root):
    root = Path(root).resolve()
    deploy = root / DEPLOY
    errors = []
    env, env_errors = parse_env(deploy / '.env')
    api, api_errors = parse_env(deploy / '.api.env')
    errors.extend(env_errors + api_errors)

    for key, default in (('API_PORT', '3006'), ('WEB_PORT', '8086')):
        value = env.get(key, default)
        if not value.isdigit() or not 1 <= int(value) <= 65535:
            errors.append('.env: {} must be a TCP port in 1..65535'.format(key))
    for key in ('API_BIND', 'WEB_BIND'):
        value = env.get(key, '127.0.0.1')
        if value not in ('127.0.0.1', 'localhost', '::1'):
            errors.append('.env: {} should stay on loopback for VPS Docker'.format(key))
    if not env.get('ECORIGHT_VERSION'):
        errors.append('.env: ECORIGHT_VERSION must be set to an explicit image tag')
    if not api.get('ADMIN_TOKEN') or len(api.get('ADMIN_TOKEN', '')) < 16:
        errors.append('.api.env: ADMIN_TOKEN must be a non-empty strong token')

    provider = api.get('LLM_PROVIDER', 'mock').lower()
    if provider not in PROVIDERS:
        errors.append('.api.env: unsupported LLM_PROVIDER (expected one of {})'.format(', '.join(sorted(PROVIDERS))))
    pool = api.get('LLM_POOL_ENABLED', '0').lower() in TRUE
    if pool:
        endpoints = []
        index = 1
        while True:
            prefix = 'LLM_EP_{}_'.format(index)
            if prefix + 'BASE_URL' not in api:
                break
            base = api.get(prefix + 'BASE_URL', '')
            model = api.get(prefix + 'MODEL', '')
            key_env = api.get(prefix + 'KEY_ENV', '')
            if not valid_url(base):
                errors.append('.api.env: {}BASE_URL must be a complete http(s) URL without query or credentials'.format(prefix))
            if not model:
                errors.append('.api.env: {}MODEL is missing'.format(prefix))
            if key_env:
                if not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*', key_env):
                    errors.append('.api.env: {}KEY_ENV must name a variable, not contain a key'.format(prefix))
                elif not api.get(key_env, '').strip():
                    errors.append('.api.env: {}KEY_ENV references missing/empty variable {}'.format(prefix, key_env))
            for field in ('TIMEOUT', 'WEIGHT'):
                value = api.get(prefix + field, '')
                if value and (not value.isdigit() or int(value) <= 0):
                    errors.append('.api.env: {}{} must be a positive integer'.format(prefix, field))
            endpoints.append(index)
            index += 1
        if not endpoints:
            errors.append('.api.env: LLM_POOL_ENABLED=1 requires LLM_EP_1_BASE_URL and contiguous endpoints from 1')
        # Detect gaps/orphans such as EP2/EP3 present while EP1 is commented out.
        for key in sorted(api):
            match = re.match(r'LLM_EP_([0-9]+)_', key)
            if match and int(match.group(1)) not in endpoints:
                errors.append('.api.env: {} is orphaned; endpoint numbers must be contiguous from LLM_EP_1'.format(key))
    elif provider != 'mock':
        if not api.get('LLM_API_KEY') and not valid_url(api.get('LLM_BASE_URL', '')):
            errors.append('.api.env: single-endpoint provider needs LLM_API_KEY or a valid LLM_BASE_URL')
    for key in ('LLM_MAX_TOKENS', 'LLM_TIMEOUT', 'LLM_MAX_RETRIES'):
        value = api.get(key, '')
        if value and (not value.isdigit() or int(value) <= 0):
            errors.append('.api.env: {} must be a positive integer'.format(key))
    return errors, len([k for k in api if re.fullmatch(r'LLM_EP_[0-9]+_BASE_URL', k)])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=ROOT)
    args = parser.parse_args(argv)
    errors, count = validate(args.root)
    if errors:
        for error in errors:
            print('error: {}'.format(error), file=sys.stderr)
        return 1
    print('PASS: deployment configuration valid (LLM pool endpoints: {})'.format(count))
    return 0


if __name__ == '__main__':
    sys.exit(main())
