#!/usr/bin/env node
// Fully offline regression tests: all HTTP, device and storage APIs are fakes.
// Uses only Node and the mobile app's existing TypeScript dev dependency.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import vm from 'node:vm';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const mobileRequire = createRequire(new URL('../mobile/ecoright-mobile/package.json', import.meta.url));
const ts = mobileRequire('typescript');
const A = 'https://a.example.test/service';
const B = 'https://b.example.test/service';
const quiet = { log() {}, warn() {}, error() {} };
const deferred = () => {
  let resolve, reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
};
const tick = async () => { for (let i = 0; i < 40; i++) await Promise.resolve(); };
const response = (items = []) => ({ ok: true, json: async () => ({ items }) });

function memory(initial = {}) {
  const data = new Map(Object.entries(initial));
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => { data.set(key, value); },
    removeItem: (key) => { data.delete(key); },
  };
}

function web(storage = memory()) {
  const elements = new Map();
  const element = (selector) => {
    if (!elements.has(selector)) elements.set(selector, {
      value: '', hidden: false, textContent: '', innerHTML: '', style: {},
      classList: { add() {}, remove() {}, toggle() {} },
      setAttribute() {}, removeAttribute() {}, addEventListener() {}, scrollIntoView() {},
      querySelectorAll: () => [], querySelector: element,
    });
    return elements.get(selector);
  };
  const document = {
    readyState: 'loading', addEventListener() {},
    querySelector: element, querySelectorAll: () => [],
    body: { classList: { remove() {} } },
  };
  let id = 0;
  const context = {
    document, localStorage: storage, URL, Map, AbortController, FormData,
    console: quiet, setTimeout, clearTimeout,
    crypto: { randomUUID: () => `web-id-${++id}` },
    fetch: async () => response(),
  };
  context.window = { crypto: context.crypto, location: new URL('https://app.example.test/') };
  const source = read('web/assets/app.js').replace(
    '  if (document.readyState',
    '  globalThis.app = { state, loadSettings, saveApiBase, loadHistory, analyze, historyCacheKey, normalizeApiBase, sessionForApi, requestScope, isCurrentScope };\n  if (document.readyState',
  );
  vm.runInNewContext(source, context);
  storage.setItem('ecoright_settings_v2', JSON.stringify({ apiBase: A, consent: true }));
  context.app.loadSettings();
  return { ...context.app, storage, context, element, switchTo(base) {
    element('#apiBaseInput').value = base;
    context.app.saveApiBase();
  } };
}

function mobile(storage = memory()) {
  let pendingFetch = async () => response();
  let prepare = async (image) => ({ ...image, fileName: 'photo.jpg' });
  const modules = {};
  const dependencies = {
    '@react-native-async-storage/async-storage': storage,
    'react-native': { Platform: { OS: 'ios' }, useColorScheme: () => 'light' },
    'expo-constants': { expoConfig: {} },
    'expo/fetch': { fetch: (...args) => pendingFetch(...args) },
    'expo-file-system': { File: class { exists = true; size = 10; } },
    './image': { prepareImageForUpload: (...args) => prepare(...args) },
    '../theme': { makeTheme: () => ({}) },
    '../app.json': JSON.parse(read('mobile/ecoright-mobile/app.json')),
  };
  const globals = {
    URL, AbortController, console: quiet, setTimeout, clearTimeout, __DEV__: true,
    process: { env: {} }, fetch: (...args) => pendingFetch(...args),
    FormData: class { append() {} },
  };
  function load(path, mocks = {}) {
    const source = read(`mobile/ecoright-mobile/src/${path}`);
    const compiled = ts.transpileModule(source, {
      fileName: path,
      compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX, esModuleInterop: true, target: ts.ScriptTarget.ES2022 },
    }).outputText;
    const module = { exports: {} };
    vm.runInNewContext(compiled, { ...globals, module, exports: module.exports,
      require(name) {
        if (Object.hasOwn(mocks, name)) return mocks[name];
        if (Object.hasOwn(modules, name)) return modules[name];
        if (Object.hasOwn(dependencies, name)) return dependencies[name];
        throw new Error(`Unexpected module: ${name}`);
      },
    });
    return module.exports;
  }
  const cache = load('services/storage.ts');
  modules['./storage'] = modules['../services/storage'] = cache;
  modules['../version'] = load('version.ts');
  const api = load('services/api.ts');
  modules['../services/api'] = api;
  return { storage, cache, api, load, setFetch(fn) { pendingFetch = fn; }, setPrepare(fn) { prepare = fn; } };
}

for (const kind of ['web', 'mobile']) {
  test(`${kind}: canonical API identity is origin + path, not query or trailing slash`, () => {
    const normalize = kind === 'web' ? web().normalizeApiBase : mobile().cache.normalizeApiBase;
    assert.equal(normalize(' HTTPS://A.Example.Test:443/service///?query=1#hash '), A);
    assert.equal(normalize('http://[::1]:3006/path/'), 'http://[::1]:3006/path');
    assert.notEqual(normalize(A), normalize('https://a.example.test/other'));
    for (const bad of ['file:///tmp/api', 'not a URL', 'https://user@example.test/']) assert.throws(() => normalize(bad));
  });
}

test('web: A -> B -> A restores IDs, isolates caches, resets visible results, keeps consent', async () => {
  const app = web();
  const id = app.state.sessionId;
  const oldScope = app.requestScope();
  app.state.currentResponse = { record_id: 'old' };
  app.state.history = [{ fileId: 'old' }];
  app.storage.setItem(app.historyCacheKey(), JSON.stringify({ items: [{ fileId: 'A-cache', results: [] }] }));
  app.context.fetch = async () => { throw new Error('offline'); };
  app.switchTo(B);
  assert.notEqual(app.state.sessionId, id);
  assert.equal(app.state.currentResponse, null);
  assert.equal(app.state.history.length, 0);
  assert.equal(app.element('#detailBody').innerHTML, '');
  await tick();
  assert.equal(app.state.history.length, 0);
  app.switchTo(A + '///?ignored=1');
  await tick();
  assert.equal(app.state.sessionId, id);
  assert.equal(app.state.history[0].fileId, 'A-cache');
  assert.equal(app.state.consent, true);
  assert.equal(app.isCurrentScope(oldScope), false, 'A -> B -> A must invalidate old A requests');
});

test('web: legacy session migrates only once, never brings global cache to B', async () => {
  const store = memory({ ecoright_session_v1: 'legacy-id', ecoright_history_cache_v1: 'old records' });
  const app = web(store);
  assert.equal(app.state.sessionId, 'legacy-id');
  assert.equal(store.getItem('ecoright_session_v1'), null);
  assert.equal(store.getItem('ecoright_history_cache_v1'), null);
  app.switchTo(B);
  assert.notEqual(app.state.sessionId, 'legacy-id');
  app.switchTo(A);
  assert.equal(app.state.sessionId, 'legacy-id');
  await tick();
});

test('web: old inflight history JSON and classification never render/cache in a new generation', async () => {
  const app = web();
  const old = deferred();
  app.context.fetch = async () => ({ ok: true, json: () => old.promise });
  const pending = app.loadHistory();
  await tick();
  app.context.fetch = async () => response();
  app.switchTo(B);
  app.switchTo(A);
  old.resolve({ items: [{ file_id: 'old-history', results: [] }] });
  await pending;
  await tick();
  assert.equal(app.state.history.length, 0);
  assert.ok(![...app.storage.data.values()].some((value) => value.includes('old-history')));

  const scan = deferred();
  app.context.fetch = async () => ({ ok: true, json: () => scan.promise });
  app.state.selectedFile = new Blob(['fake'], { type: 'image/jpeg' });
  const analyzing = app.analyze();
  await tick();
  app.context.fetch = async () => response();
  app.switchTo(B);
  scan.resolve({ success: true, record_id: 'old-result', results: [] });
  await analyzing;
  assert.equal(app.state.currentResponse, null);
  assert.equal(app.element('#resultsSection').hidden, true);
});

test('mobile: legacy migration is claimed once, survives reload, drops unscoped cache', async () => {
  const store = memory({ 'ecoright.session.v1': 'legacy-mobile', 'ecoright.history.cache.v1': '[{"file_id":"old"}]' });
  const m = mobile(store);
  const a = await m.cache.loadApiSessions(A);
  assert.equal(a[A], 'legacy-mobile');
  assert.equal(store.getItem('ecoright.history.cache.v1'), null);
  const b = await mobile(store).cache.loadApiSessions(B);
  assert.notEqual(b[B], a[A]);
  assert.equal(b[A], a[A]);
  const again = await mobile(store).cache.loadApiSessions(A + '///');
  assert.equal(again[A], a[A]);
});

test('mobile: failed legacy cleanup cannot migrate an ID to a second API', async () => {
  const store = memory({ 'ecoright.session.v1': 'legacy-mobile' });
  store.removeItem = () => { throw new Error('cleanup denied'); };
  const m = mobile(store);
  assert.equal((await m.cache.loadApiSessions(A))[A], 'legacy-mobile');
  assert.notEqual((await mobile(store).cache.loadApiSessions(B))[B], 'legacy-mobile');
});

test('mobile: cache reads/writes/clear are scoped by API AND session, including delayed writes', async () => {
  const m = mobile();
  const a = { apiBase: A, sessionId: 'same-id' };
  const b = { apiBase: B, sessionId: 'same-id' };
  const gate = deferred();
  const set = m.storage.setItem;
  m.storage.setItem = async (...args) => { await gate.promise; set(...args); };
  const write = m.cache.cacheHistory(a, [{ file_id: 'A-only' }]);
  assert.equal((await m.cache.loadCachedHistory(b)).length, 0);
  gate.resolve();
  await write;
  assert.equal((await m.cache.loadCachedHistory({ ...a, apiBase: A + '///' }))[0].file_id, 'A-only');
  assert.equal((await m.cache.loadCachedHistory({ ...a, sessionId: 'different-id' })).length, 0);
  await m.cache.clearCachedHistory(b);
  assert.equal((await m.cache.loadCachedHistory(a)).length, 1);
  await m.cache.clearCachedHistory(a);
  assert.equal((await m.cache.loadCachedHistory(a)).length, 0);
});

test('mobile: inflight JSON and image preparation are rejected across A -> B -> A', async () => {
  const m = mobile();
  m.api.configureApi({ apiBase: A, sessionId: 'a' });
  const scope = m.api.getApiScope();
  const json = deferred();
  m.setFetch(async () => ({ ok: true, json: () => json.promise }));
  const pending = m.api.getHistory();
  await tick();
  m.api.configureApi({ apiBase: B, sessionId: 'b' });
  m.api.configureApi({ apiBase: A, sessionId: 'a' });
  json.resolve({ items: [{ file_id: 'stale' }] });
  await assert.rejects(pending, /API instance changed/);
  assert.equal(m.api.isApiScopeCurrent(scope), false);
  const gate = deferred();
  m.setPrepare(() => gate.promise);
  let uploads = 0;
  m.setFetch(async () => { uploads++; return response(); });
  const classify = m.api.classifyImage({ uri: 'fake' });
  m.api.configureApi({ apiBase: B, sessionId: 'b' });
  gate.resolve({ uri: 'fake' });
  await assert.rejects(classify, /API instance changed/);
  assert.equal(uploads, 0, 'an old photo must never be uploaded to B');
});

test('mobile provider: atomically configures session/base, A -> B -> A, no consent reset', async () => {
  const m = mobile();
  let cursor = 0;
  const hooks = [];
  let effects = [];
  const sameDeps = (a, b) => a && b && a.length === b.length && a.every((value, index) => value === b[index]);
  const react = {
    createContext: () => ({ Provider: 'Provider' }),
    useState(initial) {
      const index = cursor++;
      if (!(index in hooks)) hooks[index] = typeof initial === 'function' ? initial() : initial;
      return [hooks[index], (value) => { hooks[index] = typeof value === 'function' ? value(hooks[index]) : value; }];
    },
    useRef(initial) { const index = cursor++; return hooks[index] ??= { current: initial }; },
    useMemo(fn, deps) { const index = cursor++; if (!hooks[index] || !sameDeps(hooks[index].deps, deps)) hooks[index] = { deps, value: fn() }; return hooks[index].value; },
    useCallback(fn, deps) { return react.useMemo(() => fn, deps); },
    useEffect(fn, deps) { const index = cursor++; if (!hooks[index] || !sameDeps(hooks[index], deps)) { hooks[index] = deps; effects.push(fn); } },
    Fragment: 'Fragment',
  };
  const jsx = (type, props, key) => ({ type, props, key });
  const provider = m.load('state/AppProvider.tsx', { react, 'react/jsx-runtime': { jsx, jsxs: jsx } });
  const render = () => { cursor = 0; const tree = provider.AppProvider({ children: 'app' }); const pending = effects; effects = []; pending.forEach((fn) => fn()); return tree; };
  render();
  await tick();
  let tree = render();
  let value = tree.props.value;
  assert.equal(value.hydrated, true);
  value.decideConsent(true);
  value.setApiBase(A);
  tree = render(); value = tree.props.value;
  const idA = value.sessionId;
  const keyA = tree.props.children.key;
  assert.equal(m.api.getApiBase(), A);
  assert.equal(m.api.getApiScope().sessionId, idA);
  value.setApiBase(B);
  tree = render(); value = tree.props.value;
  assert.notEqual(value.sessionId, idA);
  assert.notEqual(tree.props.children.key, keyA, 'navigation/result/history state must remount');
  assert.equal(m.api.getApiScope().sessionId, value.sessionId);
  value.setApiBase(A + '///?query=ignored');
  tree = render(); value = tree.props.value;
  assert.equal(value.sessionId, idA);
  assert.equal(value.settings.apiBase, A);
  assert.equal(value.settings.consent, true);
  assert.equal(value.settings.consentDecided, true);
  const key = tree.props.children.key;
  value.setApiBase('HTTPS://A.EXAMPLE.TEST:443/service/');
  tree = render();
  assert.equal(tree.props.children.key, key, 'equivalent base must not reset UI');
  await tick();
});
