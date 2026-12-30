#!/usr/bin/env python3
"""Static regression checks for the isolated Docker VPS deployment.

Run from the repository root with: python3 scripts/test-vps-docker-deploy.py
The suite does not require Docker or root. A real Linux Docker build and HTTP
smoke test remain required before production use.
"""
from pathlib import Path
import re
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parent.parent
DEPLOY = ROOT / 'deploy' / 'vps_docker'
SCRIPTS = ('install.sh', 'deploy.sh', 'check.sh', 'backup.sh', 'rollback.sh', 'cleanup.sh', 'release.sh')
FILES = SCRIPTS + (
    'Dockerfile', 'Dockerfile.dockerignore', 'compose.yml', 'nginx.conf',
    '.env.example', '.api.env.example', 'README.md',
)


class DockerVpsDeploymentTests(unittest.TestCase):
    def read(self, name):
        path = DEPLOY / name
        self.assertTrue(path.is_file(), f'missing {path}')
        return path.read_text(encoding='utf-8')

    def test_expected_files_exist(self):
        self.assertEqual([], [name for name in FILES if not (DEPLOY / name).is_file()])

    def test_shell_syntax(self):
        for name in SCRIPTS:
            result = subprocess.run(['bash', '-n', str(DEPLOY / name)],
                                    capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode, 0, f'{name}: {result.stderr}')

    def test_help_is_safe_and_available(self):
        for name in SCRIPTS:
            result = subprocess.run(['bash', str(DEPLOY / name), '--help'],
                                    capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode, 0, f'{name}: {result.stderr}')
            self.assertTrue(result.stdout.strip(), name)

    def test_dockerfile_is_multistage_and_minimal(self):
        source = self.read('Dockerfile')
        self.assertGreaterEqual(len(re.findall(r'^FROM ', source, re.MULTILINE)), 3)
        self.assertIn('FROM rust:1.88-bookworm AS builder', source)
        self.assertIn('FROM nginx:alpine AS web', source)
        self.assertIn('FROM debian:bookworm-slim AS runtime', source)
        self.assertIn('cargo build --locked --release -p ecoright-api -j "$CARGO_BUILD_JOBS"', source)
        self.assertIn('COPY --from=builder', source)
        self.assertIn('USER 10001:10001', source)
        self.assertIn('HEALTHCHECK', source)
        self.assertNotIn('COPY . .', source)
        runtime = source.split('FROM debian:bookworm-slim AS runtime', 1)[1]
        self.assertNotIn('rust:', runtime)
        self.assertNotIn('cargo ', runtime)

    def test_docker_context_excludes_private_material(self):
        source = self.read('Dockerfile.dockerignore')
        for entry in ('.env', '.api.env', 'data', 'backups', '.state', '.cache',
                      'uploads', 'dataset', 'mobile/ecoright-mobile/.credentials'):
            self.assertIn(entry, source, entry)

    def test_compose_isolated_and_loopback_only(self):
        source = self.read('compose.yml')
        for text in (
            'name: ecoright-vps-docker',
            'ecoright-vps-docker-api:${ECORIGHT_VERSION:-local}',
            'ecoright-vps-docker-web:${ECORIGHT_VERSION:-local}',
            'dockerfile: deploy/vps_docker/Dockerfile',
            'env_file:',
            '- .api.env',
            './data:/var/lib/ecoright',
            '127.0.0.1}:${API_PORT:-3006}:3006',
            '127.0.0.1}:${WEB_PORT:-8086}:8086',
            'cap_drop: [ALL]',
            'no-new-privileges:true',
            'profiles: [edge, tunnel]',
            'profiles: [tunnel]',
            'backend:',
            'ingress:',
            '# Keep cloudflared off backend',
        ):
            self.assertIn(text, source, text)
        self.assertNotIn('../../web/', source)
        self.assertNotIn('../../nginx.conf', source)

    def test_web_port_contract_is_consistent(self):
        compose = self.read('compose.yml')
        self.assertIn('${WEB_BIND:-127.0.0.1}:${WEB_PORT:-8086}:8086', compose)
        self.assertIn('http://127.0.0.1:8086/nginx-health', compose)
        self.assertEqual(
            re.findall(r'^\s*listen\s+(\d+)\b', self.read('nginx.conf'), re.MULTILINE),
            ['8086', '8086', '8086'],
        )
        web_stage = self.read('Dockerfile').split('FROM nginx:alpine AS web', 1)[1].split('FROM ', 1)[0]
        self.assertRegex(web_stage, r'(?m)^EXPOSE 8086$')
        self.assertIn('port web 8086', self.read('check.sh'))
        self.assertRegex(self.read('.env.example'), r'(?m)^WEB_PORT=8086$')
        for name in ('compose.yml', 'nginx.conf', 'Dockerfile', 'check.sh', 'README.md'):
            self.assertNotRegex(self.read(name), r'\b8080\b', name)
        guide = (ROOT / 'docs' / 'DEPLOY.md').read_text(encoding='utf-8')
        self.assertIn('http://web:8086', guide)
        self.assertNotIn('http://web:8080', guide)

    def test_nginx_route_boundary(self):
        source = self.read('nginx.conf')
        self.assertIn('listen 8086 default_server;', source)
        self.assertIn('proxy_pass http://api:3006', source)
        self.assertIn('sub_filter', source)
        for path in ('/admin', '/api/admin', '/api/evaluate', '/uploads/'):
            self.assertIn(path, source, path)
        self.assertIn('server_name admin.ecoright.net;', source)
        self.assertIn("proxy_set_header Host $host;", source)
        self.assertIn('proxy_pass http://api:3006;', source)
        self.assertIn('location ~ ^/(admin(/.*)?|api/admin(/.*)?|health|privacy)$', source)
        self.assertIn('location / { return 404; }', source)
        self.assertNotIn('proxy_pass http://api:3006/admin', source)

    def test_env_templates_are_non_executable_examples(self):
        for name in ('.env.example', '.api.env.example'):
            for line in self.read(name).splitlines():
                line = line.strip()
                if not line:
                    continue
                if line.startswith('#'):
                    continue
                self.assertRegex(line, r'^[A-Za-z_][A-Za-z0-9_]*=')
                self.assertNotIn('$(', line)
                self.assertNotIn('`', line)
        api = self.read('.api.env.example')
        self.assertIn('ADMIN_TOKEN=replace-with-a-long-random-secret', api)
        self.assertIn('LLM_PROVIDER=mock', api)

    def test_secrets_are_not_sourced_or_printed(self):
        for name in SCRIPTS:
            source = self.read(name)
            self.assertNotRegex(source, r'(?m)^[ \t]*(?:source|\.)[ \t]+.*(?:\.api\.env|\.env)')
            self.assertNotRegex(source, r'printf[^\n]*\$\{?(?:ADMIN_TOKEN|LLM_API_KEY|TUNNEL_TOKEN)\}?')

    def test_backup_contract(self):
        source = self.read('backup.sh')
        for text in ('--age-recipient', 'docker compose', 'stop api', 'start api',
                     '.env .api.env compose.yml Dockerfile Dockerfile.dockerignore nginx.conf data downloads',
                     'age -r', '.partial'):
            self.assertIn(text, source, text)
        self.assertIn('backups/', source)
        self.assertIn('exec 9>.state/deploy.lock', source)
        self.assertIn('flock -n 9', source)

    def test_download_volume_is_readable_by_web_uid_101(self):
        install = self.read('install.sh')
        deploy = self.read('deploy.sh')
        self.assertIn('install -d -m 0755 "$DIR/downloads"', install)
        self.assertIn('chmod 0755 "$DIR/downloads"', install)
        self.assertIn('chmod 0755 downloads', deploy)

    def test_check_supports_admin_tunnel_route(self):
        source = self.read('check.sh')
        self.assertIn("TUNNEL=1", source)
        self.assertIn("Host: admin.ecoright.net", source)
        self.assertIn("/api/admin/rules", source)
        self.assertIn('consumer_page=', source)
        self.assertNotIn('| grep -q', source)

    def test_release_wrapper_contract(self):
        source = self.read('release.sh')
        for text in (
            '--edge|--tunnel', '--apk|--artifact', '--distribution', '--age-recipient',
            '--skip-backup', 'project-version.py', 'check-deploy-config.py',
            'stage-mobile-release.py', 'backup.sh', 'deploy.sh', 'check.sh',
            'verify-vps-release.py', 'rollback.sh',
        ):
            self.assertIn(text, source, text)
        self.assertNotIn('down -v', source)
        self.assertNotIn('prune', source)

    def test_readme_states_boundaries(self):
        source = self.read('README.md')
        for text in ('../vps/README.md', '127.0.0.1:3006', '127.0.0.1:8086',
                     'http://web:8086', 'admin.ecoright.net', 'ADMIN_TOKEN',
                     'Docker daemon', '不能防御 VPS 提供商',
                     '1 GB', '多阶段', '异机', 'test-vps-docker-deploy.py'):
            self.assertIn(text, source, text)


if __name__ == '__main__':
    unittest.main()
