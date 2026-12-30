#!/usr/bin/env python3
"""Portable, standard-library regression checks for deploy/vps.

Run: python3 scripts/test-vps-deploy.py [-v]
During implementation: append --allow-missing to skip files not yet created.
Print (never execute) an optional Linux Docker nginx check: --docker-nginx-help.
No root, systemd, nginx, Docker, network access, or third-party packages needed.
Shell checks are skipped if Bash is unavailable. Shell fixtures use temporary
release trees; deployment entrypoints are only invoked with help arguments.
"""

import configparser
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
VPS = ROOT / 'deploy' / 'vps'
SCRIPTS = ('common.sh', 'install.sh', 'build-binary.sh', 'deploy.sh',
           'check.sh', 'backup.sh', 'rollback.sh')
FILES = SCRIPTS + ('.env.example', 'nginx.conf', 'ecoright.service', 'README.md')
BASH = shutil.which('bash')
ALLOW_MISSING = '--allow-missing' in sys.argv
if ALLOW_MISSING:
    sys.argv.remove('--allow-missing')


def shell_lines(source):
    """Ignore comments and join continuations, without interpreting shell code."""
    source = re.sub(r'\\\n\s*', ' ', source)
    return [line for line in source.splitlines()
            if line.strip() and not line.lstrip().startswith('#')]


def nginx_blocks(source):
    """Read directives/blocks, respecting comments and quoted meta strings.

    This is a structural contract reader, not a replacement for nginx -t.
    """
    lexer = shlex.shlex(source, posix=True, punctuation_chars='{};')
    lexer.whitespace_split = True
    lexer.escape = ''  # Nginx regex escapes (e.g. /\\.) are not shell escapes.
    # shlex can group punctuation such as ';}' in compact locations.
    tokens = iter(part for token in lexer
                  for part in (list(token) if token and set(token) <= set('{};')
                               else [token]))

    def block(nested=False):
        result, directive = [], []
        for part in tokens:
            if part == ';':
                result.append((directive, None))
                directive = []
            elif part == '{':
                result.append((directive, block(True)))
                directive = []
            elif part == '}':
                if not nested or directive:
                    raise ValueError('Unexpected closing nginx brace')
                return result
            else:
                directive.append(part)
        if nested or directive:
            raise ValueError('Unterminated nginx block/directive')
        return result

    return block()


def directives(block, name):
    return [header[1:] for header, children in block
            if header and header[0] == name and children is None]


def location_for(server, uri):
    """Select a normalized literal URI using this template's location forms."""
    locations = [(header[1:], children) for header, children in server
                 if header and header[0] == 'location']
    prefixes, regexes = [], []
    for header, children in locations:
        if header[0] == '=' and header[1] == uri:
            return children
        if header[0] in ('~', '~*'):
            regexes.append((header, children))
        elif header[0] != '=':
            prefix = header[-1]
            if uri.startswith(prefix):
                prefixes.append((len(prefix), header, children))
    longest = max(prefixes, key=lambda item: item[0]) if prefixes else None
    if longest and longest[1][0] == '^~':
        return longest[2]
    for header, children in regexes:
        if re.search(header[1], uri, re.I if header[0] == '~*' else 0):
            return children
    return longest[2] if longest else None


class DeploymentTests(unittest.TestCase):
    def source(self, name):
        path = VPS / name
        if not path.is_file():
            message = f'Missing {path}; finish deploy/vps or use --allow-missing.'
            if ALLOW_MISSING:
                self.skipTest(message)
            self.fail(message)
        return path.read_text(encoding='utf-8')

    def bash(self, command, *args, cwd=None, env=None):
        if not BASH:
            self.skipTest('Bash is unavailable; static Python checks still run.')
        result = subprocess.run([BASH, '-c', command, 'vps-test', *map(str, args)],
                                cwd=cwd, env=env, text=True, errors='replace',
                                capture_output=True, timeout=15)
        return result

    def test_expected_files_exist(self):
        missing = [name for name in FILES if not (VPS / name).is_file()]
        if missing and ALLOW_MISSING:
            self.skipTest('Still being implemented: ' + ', '.join(missing))
        self.assertEqual(missing, [], 'Missing deploy/vps files: ' + ', '.join(missing))

    def test_shell_syntax(self):
        if not BASH:
            self.skipTest('Bash is unavailable.')
        for name in SCRIPTS:
            with self.subTest(script=name):
                self.source(name)
                result = subprocess.run([BASH, '-n', str(VPS / name)], text=True,
                                        capture_output=True, timeout=15)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_secret_environment_is_not_sourced_as_shell(self):
        for name in SCRIPTS:
            with self.subTest(script=name):
                lines = shell_lines(self.source(name))
                for line in lines:
                    # Loading trusted common.sh and /etc/os-release is fine;
                    # systemd's secret EnvironmentFile must remain data, not code.
                    loads = re.findall(r'(?:^|[;&|]\s*)(?:source|\.)\s+([^;&|]+)', line)
                    for target in loads:
                        self.assertNotRegex(target, r'CONFIG_FILE|ecoright\.env|(?:^|/)\.env',
                                            f'{name}: secret configuration is sourced')
                    if re.search(r'\beval\b', line):
                        self.assertNotRegex(line, r'CONFIG_FILE|ecoright\.env|\.env',
                                            f'{name}: secret configuration is evaluated')

    def test_systemd_nonroot_and_persistent_storage(self):
        unit = configparser.ConfigParser(interpolation=None, strict=False)
        unit.optionxform = str
        unit.read_string(self.source('ecoright.service'))
        service = unit['Service']
        self.assertEqual(service['User'], 'ecoright')
        self.assertEqual(service['Group'], 'ecoright')
        self.assertEqual(service['EnvironmentFile'], '/etc/ecoright/ecoright.env')
        self.assertEqual(service['WorkingDirectory'], '/opt/ecoright/current')
        self.assertIn('/var/lib/ecoright', shlex.split(service['ReadWritePaths']))
        self.assertEqual(service['ProtectSystem'], 'strict')
        self.assertIn(service['NoNewPrivileges'].lower(), ('true', 'yes', '1'))
        self.assertEqual(int(service['UMask'], 8), 0o077)

    def test_execstart_overrides_config_without_relying_on_unit_line_order(self):
        unit = configparser.ConfigParser(interpolation=None, strict=False)
        unit.optionxform = str
        unit.read_string(self.source('ecoright.service'))
        command = shlex.split(unit['Service']['ExecStart'])
        self.assertEqual(command[0], '/usr/bin/env')
        self.assertEqual(command[-1], '/opt/ecoright/current/ecoright-api')
        assignments = dict(part.split('=', 1) for part in command[1:-1])
        expected = {'ECORIGHT_BIND': '127.0.0.1', 'ECORIGHT_PORT': '3006',
                    'ECORIGHT_DATA_DIR': '/var/lib/ecoright',
                    'ECORIGHT_RULES_DIR': '/opt/ecoright/current/rules',
                    'ECORIGHT_INSECURE_LOCAL_ADMIN': 'false'}
        for key, value in expected.items():
            self.assertEqual(assignments.get(key), value, key)
        # EnvironmentFile wins over Environment regardless of textual order.
        # The explicit env wrapper, not an ordering assertion, is the contract.

    def test_environment_example_is_data_not_executable_shell(self):
        values = {}
        for line in shell_lines(self.source('.env.example')):
            self.assertRegex(line, r'^[A-Za-z_][A-Za-z0-9_]*=')
            key, value = line.split('=', 1)
            self.assertNotIn(key, values, f'Duplicate environment key {key}')
            self.assertNotIn('$(', value)
            self.assertNotIn('`', value)
            values[key] = value
        self.assertEqual(values.get('ADMIN_TOKEN'), '')
        self.assertEqual(values.get('LLM_API_KEY'), '')
        self.assertEqual(values.get('ECORIGHT_STORE_UNCONSENTED'), 'false')
        self.assertEqual(values.get('ECORIGHT_DEFAULT_CONSENT'), 'false')
        self.assertNotEqual(values.get('ECORIGHT_INSECURE_LOCAL_ADMIN'), 'true')

    def test_nginx_loopback_ports_and_isolation(self):
        blocks = nginx_blocks(self.source('nginx.conf'))
        servers = [children for header, children in blocks if header == ['server']]
        self.assertEqual(len(servers), 2, 'Expected consumer and marketing vhosts')
        by_root = {tuple(directives(server, 'root')[0]): server for server in servers}
        app = by_root[('/opt/ecoright/current/web',)]
        site = by_root[('/opt/ecoright/current/web/site',)]
        for server in servers:
            self.assertEqual(directives(server, 'listen'), [['127.0.0.1:8086']])
            for header, child in server:
                if child is not None:
                    for upstream in directives(child, 'proxy_pass'):
                        self.assertRegex(upstream[0], r'^http://127\.0\.0\.1:3006(?:/|$)')
            for path in ('/.env', '/.git/config', '/admin', '/admin/',
                         '/admin/index.html', '/api/admin', '/api/admin/system',
                         '/api/evaluate', '/api/evaluate/jobs', '/uploads/file.jpg',
                         '/dataset/a.json', '/rules/private', '/unknown'):
                with self.subTest(root=directives(server, 'root'), path=path):
                    location = location_for(server, path)
                    self.assertIsNotNone(location)
                    self.assertEqual(directives(location, 'return'), [['404']])
                    self.assertEqual(directives(location, 'proxy_pass'), [])
            for path in ('/', '/index.html', '/assets/app.js'):
                location = location_for(server, path)
                self.assertTrue(directives(location, 'try_files'), path)
                self.assertEqual(directives(location, 'proxy_pass'), [])
        for path in ('/api/classify', '/api/batch/classify', '/api/upload',
                     '/api/history', '/api/history/123', '/api/history/123/image',
                     '/api/rules', '/api/rules/all', '/api/feedback',
                     '/api/conversation', '/api/events', '/health', '/privacy'):
            with self.subTest(consumer_api=path):
                self.assertTrue(directives(location_for(app, path), 'proxy_pass'))
        for path in ('/api/classify', '/api/history', '/api/upload', '/health'):
            self.assertEqual(directives(location_for(site, path), 'return'), [['404']])
        for path in ('/api/events', '/privacy'):
            self.assertTrue(directives(location_for(site, path), 'proxy_pass'))
        downloads = location_for(site, '/download/app.apk')
        self.assertEqual(directives(downloads, 'alias'), [['/opt/ecoright/downloads/']])

    def test_nginx_same_origin_meta_and_resource_guards(self):
        blocks = nginx_blocks(self.source('nginx.conf'))
        app = next(children for header, children in blocks if header == ['server']
                   and directives(children, 'root') == [['/opt/ecoright/current/web']])
        filters = directives(app, 'sub_filter')
        self.assertIn(['<meta name="ecoright-api-mode" content="direct">',
                       '<meta name="ecoright-api-mode" content="same-origin">'], filters)
        self.assertEqual(directives(app, 'client_max_body_size'), [['25m']])
        classify = location_for(app, '/api/classify')
        self.assertTrue(directives(classify, 'limit_req'))
        self.assertTrue(directives(classify, 'limit_conn'))
        self.assertTrue(directives(classify, 'proxy_read_timeout'))

    def test_help_is_unprivileged_and_has_no_external_side_effects(self):
        for name in SCRIPTS[1:]:
            with self.subTest(script=name):
                self.source(name)
                with tempfile.TemporaryDirectory(prefix='ecoright-vps-help-') as directory:
                    base = Path(directory)
                    fakebin = base / 'bin'
                    fakebin.mkdir()
                    log = base / 'unexpected-commands'
                    # Block privilege probes and common deployment mutators.
                    # Help must exit before any of these, even on a Linux host.
                    for tool in ('uname', 'id', 'apt-get', 'systemctl', 'nginx',
                                 'sudo', 'useradd', 'install', 'mkdir', 'rm', 'mv',
                                 'ln', 'cp', 'chmod', 'chown', 'flock', 'cargo',
                                 'curl', 'rsync', 'tar', 'openssl', 'readlink'):
                        stub = fakebin / tool
                        stub.write_text('#!/bin/sh\nprintf "%s\\n" "$0" >> "$VPS_TEST_LOG"\nexit 97\n',
                                        encoding='utf-8')
                        stub.chmod(0o755)
                    env = dict(os.environ, PATH=str(fakebin) + os.pathsep + os.defpath,
                               VPS_TEST_LOG=str(log))
                    # Copy only scripts: help should not require real config/data.
                    target = base / name
                    shutil.copy2(VPS / name, target)
                    shutil.copy2(VPS / 'common.sh', base / 'common.sh')
                    for flag in ('-h', '--help'):
                        result = self.bash('exec "$3" "$1" "$2"', target, flag, BASH,
                                           cwd=base, env=env)
                        self.assertEqual(result.returncode, 0,
                                         f'{name} {flag}: {result.stderr}')
                        self.assertTrue(result.stdout.strip(), f'{name} {flag}: no usage')
                        self.assertFalse(log.exists(), f'{name} {flag} invoked deployment tools')

    def test_build_rejects_root_and_defaults_to_one_cargo_job(self):
        self.source('build-binary.sh')
        self.source('common.sh')
        with tempfile.TemporaryDirectory(prefix='ecoright-vps-build-') as directory:
            base = Path(directory)
            deploy = base / 'deploy' / 'vps'
            deploy.mkdir(parents=True)
            for name in ('common.sh', 'build-binary.sh'):
                shutil.copy2(VPS / name, deploy / name)
            fakebin = base / 'bin'
            fakebin.mkdir()
            log = base / 'cargo-args'
            version_log = base / 'version-check-args'
            scripts = base / 'scripts'
            scripts.mkdir()
            (scripts / 'project-version.py').write_text(
                'import os, sys\n'
                'from pathlib import Path\n'
                'assert sys.argv[1:] == ["check"], sys.argv\n'
                'with Path(os.environ["VPS_TEST_VERSION_LOG"]).open("a") as log:\n'
                '    log.write("check\\n")\n'
                'sys.exit(int(os.environ["VPS_TEST_VERSION_EXIT"]))\n',
                encoding='utf-8')
            stubs = {
                'uname': 'case "$1" in -s) printf "Linux\\n";; -m) printf "x86_64\\n";; esac',
                'id': 'printf "%s\\n" "$VPS_TEST_UID"',
                'flock': 'exit 0', 'free': 'exit 0',
                'cargo': 'printf "%s\\n" "$@" > "$VPS_TEST_LOG"; exit 73',
            }
            for tool, body in stubs.items():
                path = fakebin / tool
                path.write_text('#!/bin/sh\n' + body + '\n', encoding='utf-8')
                path.chmod(0o755)
            env = dict(os.environ, PATH=str(fakebin) + os.pathsep + os.defpath,
                       VPS_TEST_UID='0', VPS_TEST_LOG=str(log),
                       VPS_TEST_VERSION_LOG=str(version_log), VPS_TEST_VERSION_EXIT='74')
            for key in ('CARGO_BUILD_JOBS', 'CARGO_BUILD_TARGET', 'CARGO_TARGET_DIR', 'BASH_ENV'):
                env.pop(key, None)
            result = self.bash('exec "$2" "$1"', deploy / 'build-binary.sh', BASH, env=env)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(log.exists(), 'Root build invoked Cargo')
            self.assertFalse(version_log.exists(), 'Root build invoked version checking')
            env['VPS_TEST_UID'] = '1000'
            result = self.bash('exec "$2" "$1"', deploy / 'build-binary.sh', BASH, env=env)
            self.assertEqual(result.returncode, 74, result.stderr)
            self.assertEqual(version_log.read_text(encoding='utf-8').splitlines(), ['check'])
            self.assertFalse(log.exists(), 'Version drift did not stop Cargo')
            self.assertFalse((deploy / '.cache').exists(), 'Version drift created build directories')
            env['VPS_TEST_VERSION_EXIT'] = '0'
            result = self.bash('exec "$2" "$1"', deploy / 'build-binary.sh', BASH, env=env)
            self.assertEqual(result.returncode, 73, result.stderr)
            self.assertEqual(version_log.read_text(encoding='utf-8').splitlines(), ['check', 'check'])
            self.assertEqual(log.read_text(encoding='utf-8').splitlines(),
                             ['build', '--locked', '--release', '-p', 'ecoright-api', '-j', '1'])
            self.assertFalse((deploy / 'app' / 'current').exists(),
                             'Failed build activated a runtime bundle')

    def test_install_preserves_configuration_and_separates_data(self):
        source = '\n'.join(shell_lines(self.source('install.sh')))
        self.assertRegex(source, r'if \[ ! -e "\$CONFIG_FILE" \]')
        self.assertRegex(source, r'openssl\s+rand\s+-hex\s+\d+')
        self.assertRegex(source, r'chmod\s+0?600\s+"\$CONFIG_FILE"')
        self.assertRegex(source, r'install\s+-d\s+-o\s+ecoright\s+-g\s+ecoright\s+-m\s+0?700\s+"\$DATA_DIR"')
        self.assertIn('/usr/sbin/nologin', source)
        self.assertNotRegex(source, r'\b(?:ufw|iptables|mkswap|swapon)\b')

    def test_deploy_and_rollback_switch_only_runtime_releases(self):
        deploy = '\n'.join(shell_lines(self.source('deploy.sh')))
        rollback = '\n'.join(shell_lines(self.source('rollback.sh')))
        self.assertRegex(deploy, r'mktemp\s+-d\s+"\$RELEASES_DIR/')
        self.assertIn('activate_release "$release"', deploy)
        self.assertIn('release_target "$INSTALL_ROOT/previous"', rollback)
        self.assertIn('activate_release "$previous"', rollback)
        for source in (deploy, rollback):
            self.assertIn('lock_deployment', source)
            self.assertNotRegex(source, r'\bcargo\s+(?:build|run)\b')
            self.assertNotRegex(source, r'\b(?:rm|rsync|cp|mv)\b[^\n]*(?:DATA_DIR|CONFIG_FILE)')

    def test_backup_is_private_and_recovers_service_via_exit_trap(self):
        source = '\n'.join(shell_lines(self.source('backup.sh')))
        self.assertRegex(source, r'\bumask\s+0?77\b')
        self.assertIn('/var/backups/ecoright/', source)
        self.assertIn('var/lib/ecoright', source)
        self.assertIn('etc/ecoright', source)
        self.assertIn('lock_deployment', source)
        self.assertIn('trap finish_backup EXIT', source)
        self.assertIn('systemctl stop "$UNIT"', source)
        self.assertIn('systemctl start "$UNIT"', source)
        self.assertIn('tar -tzf "$archive"', source)
        self.assertLess(source.index('systemctl stop "$UNIT"'),
                        source.index('tar -czf "$archive"'))

    def test_readme_contains_operator_paths_and_verification_commands(self):
        source = self.source('README.md')
        for contract in ('127.0.0.1:8086', '127.0.0.1:3006',
                         '/opt/ecoright/releases/', '/opt/ecoright/current',
                         '/etc/ecoright/ecoright.env', '/var/lib/ecoright',
                         'CHECK_SITE_HOST', 'nginx -t', 'test-vps-deploy.py'):
            self.assertIn(contract, source)
        for name in SCRIPTS[1:]:
            self.assertIn(name, source)

    def test_common_default_paths(self):
        self.source('common.sh')
        result = self.bash('source "$1"; printf "%s\\n" "$INSTALL_ROOT" '
                           '"$RELEASES_DIR" "$CONFIG_FILE" "$DATA_DIR" "$UNIT"',
                           VPS / 'common.sh')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [
            '/opt/ecoright', '/opt/ecoright/releases',
            '/etc/ecoright/ecoright.env', '/var/lib/ecoright', 'ecoright.service'])

    def test_failed_activation_restores_previous_current_on_exit(self):
        self.source('common.sh')
        with tempfile.TemporaryDirectory(prefix='ecoright-vps-activation-') as directory:
            root = Path(directory).resolve()
            releases = root / 'releases'
            releases.mkdir()
            old, new = releases / 'old', releases / 'new'
            for release in (old, new):
                release.mkdir()
                binary = release / 'ecoright-api'
                binary.write_text('#!/bin/sh\nexit 0\n', encoding='utf-8')
                binary.chmod(0o755)
            (root / 'current').symlink_to(old, target_is_directory=True)
            (root / 'previous').symlink_to(old, target_is_directory=True)
            python = shlex.quote(sys.executable)
            command = ('source "$1"; INSTALL_ROOT="$2"; '
                       'RELEASES_DIR="$INSTALL_ROOT/releases"; ')
            if not sys.platform.startswith('linux'):
                command += (
                    'mv() { [ "$1" = -Tf ] && [ "$2" = -- ] || return 99; '
                    f'{python} -I -c '
                    + shlex.quote('import os,sys; os.replace(sys.argv[1], sys.argv[2])')
                    + ' "$3" "$4"; }; '
                    'readlink() { [ "$1" = -f ] || return 99; '
                    f'{python} -I -c '
                    + shlex.quote('import os,sys; print(os.path.realpath(sys.argv[1]))')
                    + ' "$2"; }; ')
            command += (
                'nginx() { [ "$*" = -t ]; }; '
                'curl() { return 98; }; '
                'systemctl() { '
                'printf "%s\\n" "$*" >> "$INSTALL_ROOT/systemctl.log"; '
                'if [ "$1" = restart ]; then '
                '[ "$(readlink -f "$INSTALL_ROOT/current")" = "$INSTALL_ROOT/releases/old" ] '
                '|| return 42; '
                'elif [ "$1" = reset-failed ]; then return 0; '
                'else return 97; fi; }; '
                'activate_release "$INSTALL_ROOT/releases/new"')
            result = self.bash(command, VPS / 'common.sh', root)
            self.assertEqual(result.returncode, 42, result.stderr)
            self.assertTrue((root / 'current').is_symlink())
            self.assertEqual((root / 'current').resolve(), old, result.stderr)
            self.assertEqual((root / 'previous').resolve(), old)
            self.assertEqual((root / 'systemctl.log').read_text(encoding='utf-8').splitlines(),
                             ['reset-failed ecoright.service', 'restart ecoright.service',
                              'reset-failed ecoright.service', 'restart ecoright.service'])

    def test_release_links_and_validation_in_temporary_tree(self):
        self.source('common.sh')
        with tempfile.TemporaryDirectory(prefix='ecoright-vps-test-') as directory:
            root = Path(directory).resolve()
            releases = root / 'releases'
            releases.mkdir()
            release = releases / '20261210-test'
            release.mkdir()
            binary = release / 'ecoright-api'
            binary.write_text('#!/bin/sh\nexit 0\n', encoding='utf-8')
            binary.chmod(0o755)
            prelude = ('source "$1"; INSTALL_ROOT="$2"; '
                       'RELEASES_DIR="$INSTALL_ROOT/releases"; ')
            if not sys.platform.startswith('linux'):
                # The production helper targets GNU userland. Substitute only
                # these two primitives on macOS, preserving real symlink IO.
                python = shlex.quote(sys.executable)
                prelude += (
                    'mv() { [ "$1" = -Tf ] && [ "$2" = -- ] || return 99; '
                    f'{python} -I -c '
                    + shlex.quote('import os,sys; os.replace(sys.argv[1], sys.argv[2])')
                    + ' "$3" "$4"; }; '
                    'readlink() { [ "$1" = -f ] || return 99; '
                    f'{python} -I -c '
                    + shlex.quote('import os,sys; print(os.path.realpath(sys.argv[1]))')
                    + ' "$2"; }; ')
            result = self.bash(prelude +
                               'validate_release "$3"; '
                               'set_release_link current "$3"; '
                               'set_release_link previous "$3"; '
                               'release_target "$INSTALL_ROOT/current"',
                               VPS / 'common.sh', root, release)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(Path(result.stdout.strip()), release)
            for name in ('current', 'previous'):
                self.assertTrue((root / name).is_symlink())
                self.assertEqual((root / name).resolve(), release)
            self.assertEqual(list(root.glob('.current.*')), [])
            self.assertEqual(list(root.glob('.previous.*')), [])
            # Nested releases, external releases, and symlink aliases are invalid.
            outside = root / 'outside'
            outside.mkdir()
            shutil.copy2(binary, outside / 'ecoright-api')
            nested = release / 'nested'
            nested.mkdir()
            shutil.copy2(binary, nested / 'ecoright-api')
            alias = releases / 'alias'
            alias.symlink_to(release, target_is_directory=True)
            for invalid in (outside, nested, alias, releases / 'missing'):
                with self.subTest(invalid=invalid.name):
                    result = self.bash(prelude + 'validate_release "$3"',
                                       VPS / 'common.sh', root, invalid)
                    self.assertNotEqual(result.returncode, 0, result.stdout)
            binary.chmod(0o644)
            result = self.bash(prelude + 'validate_release "$3"',
                               VPS / 'common.sh', root, release)
            self.assertNotEqual(result.returncode, 0)
            binary.chmod(0o755)
            unmanaged = root / 'unmanaged'
            unmanaged.mkdir()
            result = self.bash(prelude + 'release_target "$3"',
                               VPS / 'common.sh', root, unmanaged)
            self.assertNotEqual(result.returncode, 0)


def print_docker_nginx_help():
    """An opt-in suggestion only: this function never invokes Docker."""
    mount = f'{VPS / "nginx.conf"}:/etc/nginx/conf.d/ecoright.conf:ro'
    print('Optional syntax check on an available Linux Docker host (run manually):')
    print('docker run --rm --network none --entrypoint nginx '
          f'-v {shlex.quote(mount)} nginx:stable -t')
    print('\nUse a matching source checkout on that host so the bind path exists.')
    print('No ports are published; nginx -t does not start an HTTP server. Only the')
    print('public nginx template is mounted, never the secret env or runtime data.')
    print('Pull the image first if it is not cached; the run uses no network.')
    print('This checks Linux nginx syntax/module availability, not Ubuntu package')
    print('parity, real HTTP isolation, systemd, TLS, or VPS resource capacity.')


if __name__ == '__main__':
    if '--docker-nginx-help' in sys.argv:
        print_docker_nginx_help()
    else:
        unittest.main()
