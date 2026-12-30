#!/usr/bin/env node
// Regression coverage for native static hosting versus nginx API proxying.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const app = read('web/assets/app.js');
const start = app.indexOf('  function defaultApiBase() {');
const end = app.indexOf('\n  function newSessionId()', start);
assert.ok(start >= 0 && end > start, 'API base resolver must exist');
const resolver = app.slice(start, end);

function resolveBase(url, mode = 'direct') {
  return vm.runInNewContext(`${resolver}\ndefaultApiBase()`, {
    window: { location: new URL(url) },
    document: {
      querySelector(selector) {
        assert.equal(selector, 'meta[name="ecoright-api-mode"]');
        return mode === null ? null : { content: mode };
      },
    },
  });
}

for (const [url, mode, expected] of [
  ['http://localhost:8086/', 'direct', 'http://localhost:3006'],
  ['http://127.0.0.1:8086/', 'direct', 'http://localhost:3006'],
  ['http://192.168.1.100:8086/', 'direct', 'http://192.168.1.100:3006'],
  ['http://[::1]:8086/', 'direct', 'http://[::1]:3006'],
  ['http://localhost:8099/', 'direct', 'http://localhost:3006'],
  ['http://localhost:8086/', 'same-origin', 'http://localhost:8086'],
  ['http://192.168.1.100:8086/', 'same-origin', 'http://192.168.1.100:8086'],
  ['http://localhost:8099/', 'same-origin', 'http://localhost:8099'],
  ['https://app.example.test/', 'direct', 'https://app.example.test'],
  ['https://localhost:8086/', 'direct', 'https://localhost:8086'],
  ['http://192.168.1.100:3006/', 'direct', 'http://192.168.1.100:3006'],
  ['http://localhost:8086/', null, 'http://localhost:3006'],
  ['file:///tmp/index.html', 'direct', 'http://localhost:3006'],
]) {
  test(`${mode ?? 'missing meta'}: ${url} -> ${expected}`, () => {
    assert.equal(resolveBase(url, mode), expected);
  });
}

test('native HTML defaults to direct API access; nginx opts into its proxy', () => {
  const marker = '<meta name="ecoright-api-mode" content="direct">';
  const replacement = '<meta name="ecoright-api-mode" content="same-origin">';
  assert.ok(read('web/index.html').includes(marker));
  for (const path of ['nginx.conf', 'deploy/pi/nginx.conf']) {
    const config = read(path);
    assert.ok(config.includes(`sub_filter '${marker}' '${replacement}';`), path);
    const proxiedHTML = read('web/index.html').replace(marker, replacement);
    assert.ok(proxiedHTML.includes(replacement));
  }
  // macOS deliberately shares the Pi's consumer API allowlist and HTML marker.
  assert.ok(read('deploy/macos/compose.yml').includes('../pi/nginx.conf:'));
});
