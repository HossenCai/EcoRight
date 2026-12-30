#!/usr/bin/env node
// Exercise the real admin image loader without a browser or network service.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../web/admin/admin.js', import.meta.url), 'utf8');
const init = source.lastIndexOf('  if (document.readyState');
assert.ok(init > 0);
function harness(response = async () => ({ ok: true, blob: async () => ({ type: 'image/png' }) })) {
  const requests = [], created = [], revoked = [];
  const image = {
    dataset: { adminImage: '/api/admin/images/fixture' }, isConnected: true,
    removeAttribute(name) { delete this[name]; },
  };
  const root = {
    contains: value => value === image,
    querySelectorAll: selector => selector === 'img[data-admin-image]' ? [image] : [],
  };
  const context = vm.createContext({
    sessionStorage: { getItem: () => '' }, document: root, AbortController,
    URL: {
      createObjectURL(blob) { created.push(blob); return 'blob:local-fixture'; },
      revokeObjectURL(url) { revoked.push(url); },
    },
    fetch: async (url, options) => { requests.push({ url, options }); return response(); },
  });
  vm.runInContext(source.slice(0, init) + '\n globalThis.fixture = { state, adminImageUrl, loadImages, releaseImages };\n})();', context);
  context.fixture.state.token = 'fixture-admin-credential';
  context.fixture.state.apiBase = 'https://api.example.test';
  return { ...context.fixture, image, root, requests, created, revoked };
}
const settle = () => new Promise(resolve => setImmediate(resolve));

test('admin image path never includes a credential or query string', () => {
  const h = harness();
  assert.equal(h.adminImageUrl({ image: { file_id: 'a/b' } }), '/api/admin/images/a%2Fb');
  assert.equal(h.adminImageUrl({}), '');
});

test('image fetch authenticates with a header and renders only a Blob URL', async () => {
  const h = harness();
  h.loadImages(h.root);
  await settle();
  assert.equal(h.requests.length, 1);
  assert.equal(h.requests[0].url, 'https://api.example.test/api/admin/images/fixture');
  assert.equal(h.requests[0].options.headers['X-Admin-Token'], 'fixture-admin-credential');
  assert.equal(h.image.src, 'blob:local-fixture');
  h.releaseImages(h.root);
  assert.deepEqual(h.revoked, ['blob:local-fixture']);
  assert.equal(h.image.src, undefined);
});

test('logout or DOM replacement aborts pending image loads', async () => {
  let finish;
  const h = harness(async () => ({ ok: true, blob: () => new Promise(resolve => { finish = resolve; }) }));
  h.loadImages(h.root);
  await settle();
  h.releaseImages(h.root);
  assert.ok(h.requests[0].options.signal.aborted);
  finish({});
  await settle();
  assert.equal(h.created.length, 0);
  assert.equal(h.image.src, undefined);
});

test('detached images and changed credentials cannot receive stale blobs', async () => {
  for (const detach of [true, false]) {
    let finish;
    const h = harness(async () => ({ ok: true, blob: () => new Promise(resolve => { finish = resolve; }) }));
    h.loadImages(h.root);
    await settle();
    if (detach) h.image.isConnected = false;
    else h.state.token = 'different-fixture';
    finish({});
    await settle();
    assert.equal(h.created.length, 0);
  }
});

test('failed image requests do not create Blob URLs', async () => {
  const h = harness(async () => ({ ok: false, status: 404, json: async () => ({}) }));
  h.loadImages(h.root);
  await settle();
  assert.equal(h.created.length, 0);
  assert.equal(h.image.alt, 'Image unavailable');
});
