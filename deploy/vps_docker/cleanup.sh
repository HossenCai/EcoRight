#!/usr/bin/env bash
# Standalone, opt-in cleanup. Requires Ubuntu's python3, Git and Docker Compose v2.
set -euo pipefail
DIR="$(cd -- "$(dirname -- "$0")" && pwd -P)"
command -v python3 >/dev/null || { printf '%s\n' '缺少 python3。' >&2; exit 1; }
exec python3 -I - "$DIR" "$@" <<'PY'
import argparse
from contextlib import ExitStack
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys

DEPLOY = Path(sys.argv[1])
ROOT = DEPLOY.parent.parent
parser = argparse.ArgumentParser(description='Docker VPS 安全清理：默认预览，不停止服务，不使用全局 prune。')
parser.add_argument('--report', action='store_true', help='仅预览，即使同时传入 --apply 也不删除')
parser.add_argument('--apply', action='store_true', help='执行显式选择的清理项目')
parser.add_argument('--yes', action='store_true', help='跳过终端确认；仍需 --apply 和清理项目选项')
parser.add_argument('--remove-stopped-containers', action='store_true', help='仅删除本部署已退出/created/dead 的容器，不删卷')
parser.add_argument('--remove-old-images', action='store_true', help='仅删除本项目未被容器引用、非当前/rollback 镜像的旧标签')
parser.add_argument('--remove-source', action='store_true', help='仅删除白名单中已被 Git 跟踪且无修改的源码/文档文件；保留 .git 和整个 deploy/')
parser.add_argument('--remove-checkout-extras', action='store_true', help='删除 checkout 中除 deploy/vps_docker/ 外的所有内容；适用于已确认可从可信仓库恢复的源码副本')
args = parser.parse_args(sys.argv[2:])
APPLY = args.apply and not args.report
DC = ['docker', 'compose', '--env-file', str(DEPLOY / '.env'), '-f', str(DEPLOY / 'compose.yml')]
REPOS = ('ecoright-vps-docker-api', 'ecoright-vps-docker-web')
# Never recursively delete a source directory: it may contain ignored user data.
SOURCE_PATHS = ['crates', 'web', 'rules', 'docs', 'mobile', 'brand', 'openspec', 'scripts', '.github',
                'Cargo.toml', 'Cargo.lock', 'Dockerfile', 'docker-compose.yml', 'nginx.conf',
                'tsconfig.json', 'config.yaml', 'evaluate.sh', 'start-services.sh', 'stop-services.sh',
                'LLM_SETUP.md', 'QUICKSTART.md']


def fail(message):
    raise RuntimeError(message)


def run(command):
    # Never echo captured output on failure: Compose config/inspect can contain secrets.
    result = subprocess.run(command, cwd=DEPLOY, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        fail('命令执行失败（输出已隐藏以防泄露密钥）：' + ' '.join(command[:2]))
    return result.stdout.decode('utf-8', errors='strict')


def git(*arguments):
    return run(['git', '-c', 'safe.directory=' + str(ROOT), '-C', str(ROOT), *arguments])


def source_check():
    if not (ROOT / '.git').exists():
        fail('找不到仓库的 .git 元数据；--remove-source 只适用于完整 Git checkout。若此目录来自 ZIP/源码复制，不要直接清理源码，请保留或手动核对文件。')
    if git('rev-parse', '--show-toplevel').strip() != str(ROOT):
        fail('Git 根目录不匹配；拒绝删除源码。')
    if git('status', '--porcelain', '--untracked-files=no', '--', *SOURCE_PATHS).strip():
        fail('待清理源码中存在 Git 修改/暂存/删除；请先在其他位置保存或处理，不会自动丢弃修改。')


def inventory():
    # No environment values or container command lines are printed.
    config = json.loads(run(DC + ['--profile', '*', 'config', '--format', 'json']))
    if config.get('name') != 'ecoright-vps-docker':
        fail('Compose 项目名不是 ecoright-vps-docker；拒绝清理。')
    ids = run(['docker', 'ps', '-aq']).split()
    containers = json.loads(run(['docker', 'inspect', *ids])) if ids else []
    protected = {c['Image'] for c in containers}  # Include stopped and other projects.
    for service in ('api', 'web', 'cloudflared'):
        ref = config.get('services', {}).get(service, {}).get('image')
        if not ref:
            fail('Compose 缺少镜像配置：' + service)
        # Require the currently configured images to exist before deleting anything.
        protected.add(json.loads(run(['docker', 'image', 'inspect', ref]))[0]['Id'])
    images = []
    for repo in REPOS:
        lines = run(['docker', 'image', 'ls', '--no-trunc', '--format', '{{json .}}', repo]).splitlines()
        images.extend(json.loads(line) for line in lines if line)
    for image in images:
        if image['Tag'] == 'rollback':
            protected.add(image['ID'])  # Preserve every alias of a rollback image.
    old = sorted({(i['Repository'] + ':' + i['Tag'], i['ID']) for i in images
                  if i['Repository'] in REPOS and i['Tag'] not in ('rollback', '<none>')
                  and i['ID'] not in protected})
    stopped = []
    mounts = []
    for c in containers:
        mounts.extend(Path(m['Source']).resolve() for m in c.get('Mounts', []) if m.get('Type') == 'bind')
        labels = c.get('Config', {}).get('Labels') or {}
        if (labels.get('com.docker.compose.project') == 'ecoright-vps-docker'
                and labels.get('com.docker.compose.project.working_dir') == str(DEPLOY)
                and c.get('State', {}).get('Status') in ('exited', 'created', 'dead')):
            stopped.append((c['Id'], c['Name'].lstrip('/')))
    return stopped, old, mounts


def safe_source(path, mounts):
    # Refuse symlinked ancestors, escaped paths and host/container mounts.
    if not path.is_relative_to(ROOT):
        fail('源码路径越界。')
    for parent in path.parents:
        if parent == ROOT:
            break
        if parent.is_symlink():
            fail('源码上级目录是符号链接：' + str(parent))
    if path.is_symlink() or not path.is_file():
        fail('待删除源码不是普通文件：' + str(path))
    resolved = path.resolve()
    if any(resolved == m or resolved.is_relative_to(m) or m.is_relative_to(resolved) for m in mounts):
        fail('源码文件被容器绑定挂载，拒绝删除：' + str(path))
    if os.path.ismount(path):
        fail('源码文件是挂载点：' + str(path))


def checkout_extras():
    deploy_root = ROOT / 'deploy'
    if not ROOT.is_dir() or ROOT.is_symlink() or not deploy_root.is_dir() or deploy_root.is_symlink():
        fail('checkout 根目录或 deploy/ 不是普通目录；拒绝清理。')
    if not DEPLOY.is_dir() or DEPLOY.is_symlink() or DEPLOY.resolve() != DEPLOY:
        fail('deploy/vps_docker 必须是实际目录而非符号链接；拒绝清理。')
    # The project checkout is explicitly expendable except for the deployment tree.
    paths = [p for p in ROOT.iterdir() if p != deploy_root]
    paths.extend(p for p in deploy_root.iterdir() if p != DEPLOY)
    return sorted(paths, key=lambda p: str(p))


def safe_checkout_extra(path, mounts):
    if path.is_symlink():
        fail('清理候选包含符号链接，拒绝批量删除：' + str(path))
    if not path.resolve().is_relative_to(ROOT):
        fail('清理候选越出 checkout 根目录：' + str(path))
    if path == DEPLOY or path.is_relative_to(DEPLOY):
        fail('清理候选指向部署目录：' + str(path))
    if os.path.ismount(path):
        fail('清理候选是挂载点：' + str(path))
    resolved = path.resolve()
    if any(resolved == m or resolved.is_relative_to(m) or m.is_relative_to(resolved) for m in mounts):
        fail('清理候选包含容器绑定挂载路径，拒绝删除：' + str(path))


def delete_path(path):
    import shutil
    if path.is_dir():
        shutil.rmtree(path)
    else:
        path.unlink()


def main():
    with ExitStack() as resources:
        clean(resources)


def clean(resources):
    if os.geteuid() != 0:
        fail('请用 sudo bash deploy/vps_docker/cleanup.sh 运行。')
    if DEPLOY.name != 'vps_docker' or DEPLOY.parent.name != 'deploy' or ROOT == Path('/'):
        fail('脚本目录不符合预期。')
    for name in ('.env', '.api.env', 'compose.yml'):
        if not (DEPLOY / name).is_file():
            fail('缺少部署文件：' + name)
    for name in ('data', 'downloads'):
        if not (DEPLOY / name).is_dir():
            fail('缺少部署目录：' + name)

    # Match deploy.sh's lock; never overlap a source deletion with a local build.
    # Preview does not create a lock or any other file.
    lock = None
    if APPLY:
        (DEPLOY / '.state').mkdir(mode=0o700, exist_ok=True)
        lock = resources.enter_context((DEPLOY / '.state' / 'deploy.lock').open('a'))
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            fail('已有部署/清理操作运行中。')

    stopped, old, mounts = inventory()
    source = []
    extras = []
    if args.remove_source:
        source_check()
        source = [ROOT / p for p in git('ls-files', '-z', '--', *SOURCE_PATHS).split('\0') if p]
        for path in source:
            safe_source(path, mounts)
    if args.remove_checkout_extras:
        extras = checkout_extras()
        for path in extras:
            safe_checkout_extra(path, mounts)

    print('部署目录（完整保留）：', DEPLOY)
    print('始终保留：deploy/vps_docker/ 及其中的 .env、.api.env、data/、downloads/、backups/ 和部署文件。')
    print('不会删除：运行中/暂停/重启中的容器、卷、网络、当前/rollback 镜像、cloudflared 镜像、Docker 构建缓存。')
    print('源码清理模式不会触碰 Docker builder、宿主机其他路径或 deploy/vps_docker/ 内的任何文件。')
    print('\n本部署已停止容器：', '选中' if args.remove_stopped_containers else '仅列出，不删除')
    for cid, name in stopped:
        print(' ', name, cid[:12])
    print('\n本项目可删除的旧镜像标签：', '选中' if args.remove_old_images else '仅列出，不删除')
    for ref, iid in old:
        print(' ', ref, iid[:19])
    if args.remove_source:
        print('\n将逐个删除以下 Git 已跟踪、无修改的文件（不递归删除目录）：')
        for path in source:
            print(' ', path.relative_to(ROOT))
        print('总计：', len(source), '文件；源码清理后不能直接运行 deploy.sh 构建。')
    if args.remove_checkout_extras:
        print('\n将删除 checkout 下列所有其他目录/文件；不会删除 deploy/vps_docker/：')
        for path in extras:
            print(' ', path.relative_to(ROOT))
        print('总计：', len(extras), '项。若此项目不是可丢弃的源码副本，不要继续。')
    if not APPLY:
        print('\n预览完成，没有删除任何内容。执行需 --apply 和明确的 --remove-* 选项。')
        return
    if not any((args.remove_stopped_containers, args.remove_old_images, args.remove_source,
                args.remove_checkout_extras)):
        fail('没有指定清理项目。')
    if not args.yes:
        phrase = 'DELETE SOURCE' if (args.remove_source or args.remove_checkout_extras) else 'DELETE'
        print('\n确认不可逆删除请输入 ' + phrase + '：', flush=True)
        try:
            # Only read: buffered r+ can require seeking, which Linux TTYs do not support.
            # stdin contains this embedded Python program, so do not use input().
            with open('/dev/tty', 'r', encoding='utf-8') as tty:
                answer = tty.readline().strip()
        except OSError as error:
            fail('无法读取交互终端（' + str(error) + '）；取消。无人值守需显式 --yes。')
        if answer != phrase:
            fail('确认不匹配；已取消。')

    # Recheck Docker references and Git state after the user confirms.
    stopped_now, old_now, mounts_now = inventory()
    if args.remove_source:
        source_check()
        for path in source:
            safe_source(path, mounts_now)
    if args.remove_checkout_extras:
        extras_now = checkout_extras()
        if [(p, p.lstat().st_dev, p.lstat().st_ino) for p in extras_now] != [
                (p, p.lstat().st_dev, p.lstat().st_ino) for p in extras]:
            fail('确认后 checkout 文件列表或目录对象发生变化；拒绝清理，请重新预览。')
        for path in extras_now:
            safe_checkout_extra(path, mounts_now)
    if args.remove_stopped_containers:
        for cid, name in stopped:
            if (cid, name) in stopped_now:
                # No --force, no --volumes. Docker refuses if it has started meanwhile.
                run(['docker', 'container', 'rm', cid])
                print('已删除停止容器：', name)
    if args.remove_old_images:
        for ref, iid in old:
            if (ref, iid) in old_now:
                # No force: Docker must refuse on conflicts.
                run(['docker', 'image', 'rm', ref])
                print('已删除旧镜像标签：', ref)
    if args.remove_source:
        for path in source:
            path.unlink()
        # Empty directories are intentionally left: never touch ignored user data.
        print('已删除白名单中的 Git 源码文件；Git 历史、部署目录和未跟踪文件均保留。')
        print('恢复上述文件：在仓库根目录执行 git restore --worktree -- ' + ' '.join(SOURCE_PATHS))
    if args.remove_checkout_extras:
        for path in extras:
            delete_path(path)
        print('已删除 checkout 中 deploy/vps_docker/ 以外的全部内容。')
        print('当前部署不再包含源码或 Git 元数据；下次更新/构建前需重新同步可信源码。')
    print('清理完成；未停止服务。请运行 sudo bash deploy/vps_docker/check.sh --tunnel 验证。')


try:
    main()
except (RuntimeError, OSError, ValueError, subprocess.SubprocessError) as error:
    print('清理中止：' + str(error), file=sys.stderr)
    sys.exit(1)
PY
