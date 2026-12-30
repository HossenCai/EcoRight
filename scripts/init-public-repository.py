#!/usr/bin/env python3
"""Initialize a fresh one-commit public repository with the release identity.

Run only inside a validated source export. The script refuses an existing Git
repository and never configures a remote or contacts an external service.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys

NAME = 'Hossen'
EMAIL = 'hossen.cai@gmail.com'


def run(args, root, *, env=None):
    subprocess.run(args, cwd=root, env=env, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='existing validated source export')
    parser.add_argument('--release-contract', action='store_true',
                        help='also require the complete EcoRight release tree before git init')
    args = parser.parse_args()
    root = args.directory.absolute()
    if not root.is_dir() or root.resolve() != root:
        parser.error('directory must be an existing, resolved directory (no symlinks)')
    if (root / '.git').exists() or (root / '.git').is_symlink():
        parser.error('refusing to modify a directory that already has Git metadata')
    guard = root / 'scripts' / 'check-public-source.py'
    if not guard.is_file() or guard.is_symlink() or guard.parent.is_symlink():
        parser.error('source export needs a regular scripts/check-public-source.py (no symlinks)')
    if subprocess.run(['git', 'rev-parse', '--show-toplevel'], cwd=root,
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
        parser.error('source export must not be inside an existing Git repository')
    run([sys.executable, '-B', str(guard), '--directory', str(root)], root)
    if args.release_contract:
        contract = root / 'scripts' / 'check-public-tree.py'
        if not contract.is_file():
            parser.error('source export is missing scripts/check-public-tree.py')
        run([sys.executable, '-B', str(contract), '--directory', str(root)], root)

    env = os.environ.copy()
    env.update({
        'GIT_AUTHOR_NAME': NAME,
        'GIT_AUTHOR_EMAIL': EMAIL,
        'GIT_COMMITTER_NAME': NAME,
        'GIT_COMMITTER_EMAIL': EMAIL,
    })
    run(['git', 'init', '--template=', '-b', 'main'], root, env=env)
    run(['git', 'config', '--local', 'user.name', NAME], root, env=env)
    run(['git', 'config', '--local', 'user.email', EMAIL], root, env=env)
    run(['git', 'add', '--all', '--force'], root, env=env)
    run(['git', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null',
         'commit', '-s', '-m', 'Initial public source release'], root, env=env)

    # Fail closed if Git did not create the expected standalone commit metadata.
    commit = subprocess.check_output(
        ['git', 'show', '-s', '--format=%H%n%an <%ae>%n%cn <%ce>%n%B', 'HEAD'],
        cwd=root, text=True, env=env)
    fields = commit.splitlines()
    expected = f'{NAME} <{EMAIL}>'
    if (len(fields) < 4 or fields[1] != expected or fields[2] != expected
            or f'Signed-off-by: {expected}' not in fields[3:]):
        raise RuntimeError('created commit identity or DCO sign-off did not match the release identity')
    parents = subprocess.check_output(
        ['git', 'rev-list', '--parents', '-n', '1', 'HEAD'], cwd=root, text=True, env=env).split()
    if len(parents) != 1:
        raise RuntimeError('initial public commit unexpectedly has a parent')
    branches = subprocess.check_output(
        ['git', 'branch', '--format=%(refname:short)'], cwd=root, text=True, env=env).splitlines()
    tags = subprocess.check_output(['git', 'tag', '--list'], cwd=root, text=True, env=env).splitlines()
    remotes = subprocess.check_output(['git', 'remote'], cwd=root, text=True, env=env).splitlines()
    status = subprocess.check_output(
        ['git', 'status', '--porcelain'], cwd=root, text=True, env=env).strip()
    local_name = subprocess.check_output(
        ['git', 'config', '--local', '--get', 'user.name'], cwd=root, text=True, env=env).strip()
    local_email = subprocess.check_output(
        ['git', 'config', '--local', '--get', 'user.email'], cwd=root, text=True, env=env).strip()
    if branches != ['main'] or tags or remotes or status:
        raise RuntimeError('public repository has unexpected refs, remotes or working-tree changes')
    if local_name != NAME or local_email != EMAIL:
        raise RuntimeError('repository-local Git identity did not match the release identity')
    print(f'Created standalone public commit {fields[0]}')
    print(f'Author, committer and DCO sign-off: {expected}')
    print('No remote was configured.')


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        print(f'command failed with exit code {error.returncode}', file=sys.stderr)
        sys.exit(error.returncode or 1)
