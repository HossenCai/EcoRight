#!/usr/bin/env python3
"""Check tracked files (default) or an exported directory for private material.

This is a local, conservative release guard, not a replacement for a dedicated
secret scanner. Findings report paths/line numbers and never secret values.
"""
import argparse
from pathlib import Path
import re
import subprocess
import sys

PRIVATE_PARTS = {
    '.git', '.credentials', '.aws', '.codex', '.agents', '.code-review-graph',
    'node_modules', '.expo', '__pycache__', '.DS_Store', '__MACOSX',
}
PRIVATE_ROOTS = {'session', 'archive', 'events', 'settings', 'uploads', 'dataset',
                 'data', 'target', 'builds', 'backups', 'test-cases', 'reports'}
SECRET_EXTENSIONS = {'.keystore', '.jks', '.pem', '.key', '.p12', '.pfx', '.apk', '.ipa', '.aab', '.pyc', '.pyo'}
PATTERNS = {
    'private key': re.compile(rb'-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----'),
    'provider credential': re.compile(
        rb'\b(?:sk-(?:proj-|or-v1-)?[A-Za-z0-9_-]{24,}|nvapi-[A-Za-z0-9_-]{20,}'
        rb'|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}'
        rb'|AIza[A-Za-z0-9_-]{30,}|AKIA[0-9A-Z]{16})'),
}


def issues(root, relative):
    parts = relative.parts
    if (any(part in PRIVATE_PARTS for part in parts)
            or relative.name.startswith('._')  # macOS AppleDouble sidecar
            or parts[0] in PRIVATE_ROOTS
            or relative.suffix.lower() in SECRET_EXTENSIONS
            or any(part.startswith('.env') and part != '.env.example' for part in parts)
            or relative.name == 'keystore.properties'
            or relative.name.startswith('service-account') and relative.suffix == '.json'
            or parts[:3] in [('mobile', 'ecoright-mobile', 'android'), ('mobile', 'ecoright-mobile', 'ios')]
            or parts[:3] in [('deploy', 'pi', 'app'), ('deploy', 'pi', 'data'),
                             ('deploy', 'pi', 'backups'), ('deploy', 'macos', 'data'),
                             ('deploy', 'macos', 'backups'), ('deploy', 'vps', 'app'),
                             ('deploy', 'vps', '.cache'), ('deploy', 'vps_docker', 'data'),
                             ('deploy', 'vps_docker', 'downloads'), ('deploy', 'vps_docker', 'backups'),
                             ('deploy', 'vps_docker', '.state'), ('deploy', 'vps_docker', '.cache')]):
        yield f'{relative}: private/runtime artifact'
        return
    path = root / relative
    if path.is_symlink() or any(parent.is_symlink() for parent in path.parents
                                if parent != root and parent.is_relative_to(root)):
        yield f'{relative}: symlink requires explicit release review'
        return
    if path.is_dir():
        return
    if not path.is_file():
        yield f'{relative}: missing or non-regular source file'
        return
    data = path.read_bytes()
    if b'\x00' in data[:8192]:
        return
    for label, pattern in PATTERNS.items():
        for match in pattern.finditer(data):
            line = data[:match.start()].count(b'\n') + 1
            yield f'{relative}:{line}: {label}'


def check(root, paths):
    findings = [finding for path in paths for finding in issues(root, path)]
    for finding in findings:
        print(finding, file=sys.stderr)
    if findings:
        print(f'FAIL: {len(findings)} public-source findings (values omitted)', file=sys.stderr)
        return False
    print(f'PASS: {len(paths)} source paths checked; no private paths or recognized credentials')
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--directory', type=Path, help='scan every file in a clean export, including hidden files')
    args = parser.parse_args()
    if args.directory:
        root = args.directory.absolute()
        if not root.is_dir() or root.resolve() != root:
            parser.error('directory must be an existing, resolved directory (no symlinks)')
        paths = sorted(p.relative_to(root) for p in root.rglob('*'))
    else:
        root = Path(__file__).resolve().parent.parent
        names = subprocess.check_output(['git', 'ls-files', '-z'], cwd=root).decode().split('\0')
        paths = [Path(name) for name in names if name]
    return 0 if check(root, paths) else 1


if __name__ == '__main__':
    sys.exit(main())
