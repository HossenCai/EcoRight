#!/usr/bin/env python3
"""Export audited HEAD through git archive, without repository history.

The destination must not exist. This never initializes Git, creates a remote,
or pushes anything. Run validation in the resulting directory before release.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile


def extract_archive(archive, staging):
    """Extract only ordinary files/directories, never links or traversal entries."""
    with tarfile.open(archive) as tar:
        seen = set()
        for member in tar:
            relative = Path(member.name)
            if (relative.is_absolute() or '..' in relative.parts or not relative.parts
                    or relative in seen or not (member.isfile() or member.isdir())):
                raise ValueError(f'unsafe archive entry: {member.name}')
            seen.add(relative)
            target = staging / relative
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(member) as source, target.open('xb') as output:
                    shutil.copyfileobj(source, output)
                target.chmod(0o755 if member.mode & 0o111 else 0o644)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('destination', type=Path)
    parser.add_argument('--release-contract', action='store_true',
                        help='also verify release inputs, GitHub files, local links and version consistency')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    destination = args.destination.absolute()
    if os.path.lexists(destination):
        parser.error('destination already exists; choose a new empty location')
    # Reject symlinked parents and accidental exports into ignored build/data trees.
    if not destination.parent.is_dir() or destination.parent.resolve() != destination.parent:
        parser.error('destination parent must be an existing, resolved directory')
    if destination.is_relative_to(root):
        parser.error('destination must be outside this checkout')
    status = subprocess.check_output(['git', 'status', '--porcelain'], cwd=root)
    if status.strip():
        parser.error('commit all source changes before exporting HEAD')
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip()
    with tempfile.TemporaryDirectory(prefix='.ecoright-public-', dir=destination.parent) as directory:
        staging = Path(directory) / 'source'
        staging.mkdir()
        archive = Path(directory) / 'source.tar'
        subprocess.run(['git', 'archive', '--format=tar', '--output', str(archive), revision],
                       cwd=root, check=True)
        try:
            extract_archive(archive, staging)
        except (ValueError, OSError, tarfile.TarError) as error:
            parser.error(f'{error}; nothing was published')
        # Subprocesses avoid dynamic-import __pycache__ writes in either tree.
        checks = [('check-public-source.py', '--directory', str(staging))]
        if args.release_contract:
            checks.append(('check-public-tree.py', '--directory', str(staging)))
            checks.append(('project-version.py', '--root', str(staging), 'check'))
        for name, *arguments in checks:
            result = subprocess.run([sys.executable, '-B', str(root / 'scripts' / name),
                                     *arguments], cwd=root)
            if result.returncode:
                parser.error(f'export failed {name}; nothing was published')
        if os.path.lexists(destination):
            parser.error('destination appeared during export; refusing to overwrite it')
        os.rename(staging, destination)
    print(f'Exported source commit: {revision}')
    print(f'Clean source directory: {destination}')
    print('No .git directory or old commits were exported. Validate this directory before initializing a new repository.')


if __name__ == '__main__':
    main()
