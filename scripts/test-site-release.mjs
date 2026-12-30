#!/usr/bin/env node
// Source-page behavior tests: no network, telemetry, framework or browser required.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const html = readFileSync(new URL('../web/site/index.html', import.meta.url), 'utf8');
const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];
const source = script.replace(/initLang\(\);\s*initDownloads\(\);\s*trackPageview\(\);\s*$/, '');
const version = html.match(/name="ecoright-version" content="([^"]+)"/)[1];
const repository = 'https://github.com/HossenCai/EcoRight';

class Element {
  constructor(attributes = {}) { this.attributes = attributes; this.hidden = true; this.textContent = ''; this.children = {}; }
  getAttribute(name) { return this.attributes[name]; }
  setAttribute(name, value) { this.attributes[name] = value; }
  querySelector(selector) { return this.children[selector]; }
}
function harness({ release, manifestStatus = 200, headStatus = 200, networkFailure = false, length = null } = {}) {
  const nodes = new Map();
  nodes.set('meta[name="ecoright-version"]', { content: version });
  nodes.set('meta[name="description"]', new Element());
  const translated = [...html.matchAll(/data-i18n="([^"]+)"/g)].map(m => new Element({ 'data-i18n': m[1] }));
  const buttons = ['en', 'zh', 'ms', 'ta'].map(lang => Object.assign(new Element(), { dataset: { lang } }));
  for (const platform of ['android', 'ios']) {
    nodes.set(`[data-download="${platform}"]`, new Element());
    nodes.set(`[data-download-missing="${platform}"]`, Object.assign(new Element(), { hidden: false }));
    const details = new Element();
    details.children['[data-release-size]'] = new Element();
    details.children['[data-release-sha]'] = new Element();
    nodes.set(`[data-release-details="${platform}"]`, details);
  }
  nodes.set('[data-ios-installation]', new Element());
  const calls = [];
  const fetch = async (url, options) => {
    calls.push([url, options]);
    if (networkFailure) throw Error('fixture offline');
    if (url === 'assets/releases.json') return { ok: manifestStatus === 200, json: async () => release };
    return { ok: headStatus === 200, headers: { get: () => length } };
  };
  const document = {
    documentElement: {},
    querySelector: selector => nodes.get(selector),
    querySelectorAll: selector => {
      if (selector === '[data-source-version]') return [new Element(), new Element()];
      if (selector === '[data-i18n]') return translated;
      if (selector === '.langs button') return buttons;
      throw Error(`unexpected query: ${selector}`);
    },
  };
  const context = vm.createContext({ document, window: { fetch }, fetch, URLSearchParams,
    location: { search: '', pathname: '/' }, localStorage: { getItem: () => null }, navigator: { language: 'en' } });
  vm.runInContext(source, context);
  return { context, nodes, calls, translated };
}
function artifact(platform, overrides = {}) {
  return { version, build: '5', file: `ecoright-${version}-5.${platform === 'android' ? 'apk' : 'ipa'}`,
    bytes: 1234, sha256: 'a'.repeat(64), ...(platform === 'ios' ? {
      distribution: 'ad-hoc', installation: 'Registered devices only; install using the matching provisioning profile.',
    } : {}), ...overrides };
}
const run = async h => { await vm.runInContext('initDownloads()', h.context); return h; };

test('inline JavaScript parses; all four dictionaries cover every translation key', () => {
  new vm.Script(script);
  const h = harness();
  const keys = [...html.matchAll(/data-i18n="([^"]+)"/g)].map(m => m[1]);
  for (const lang of ['en', 'zh', 'ms', 'ta']) {
    for (const key of keys) assert.ok(vm.runInContext(`I18N[${JSON.stringify(lang)}][${JSON.stringify(key)}]`, h.context), `${lang}: ${key}`);
    vm.runInContext(`apply('${lang}')`, h.context);
    assert.ok(h.translated.every(el => el.textContent.length > 0));
  }
});
test('source entry is available in the footer and both source version spans match the meta', () => {
  assert.ok(html.slice(html.indexOf('<footer')).includes(`href="${repository}"`));
  assert.ok(html.includes(`href="${repository}#license"`));
  assert.ok(html.includes(`href="${repository}/releases"`));
  assert.equal([...html.matchAll(/data-source-version>([^<]+)</g)].length, 2);
  for (const match of html.matchAll(/data-source-version>([^<]+)</g)) assert.equal(match[1], version);
  assert.ok(!html.includes('ecoright-latest.apk'));
  assert.ok(!html.includes('76 MB'));
  assert.ok(html.includes('[hidden] { display: none !important; }'));
  for (const platform of ['android', 'ios']) assert.match(html, new RegExp(`<a[^>]*data-download="${platform}"[^>]*hidden>`));
  // Translation must never replace links or version spans nested in its node.
  assert.ok(!/<(?:p|div)[^>]*data-i18n[^>]*>[^<]*<(?:a|span)/.test(html));
});
for (const fixture of [
  { name: 'source-only manifest', release: { version, android: null, ios: null } },
  { name: 'missing manifest', manifestStatus: 404 },
  { name: 'offline', networkFailure: true },
  { name: 'wrong version', release: { version: '999.0.0', android: artifact('android') } },
]) test(`${fixture.name} never enables downloads`, async () => {
  const h = await run(harness(fixture));
  for (const platform of ['android', 'ios']) {
    const link = h.nodes.get(`[data-download="${platform}"]`);
    assert.equal(link.hidden, true);
    assert.equal(link.getAttribute('href'), undefined);
    assert.equal(h.nodes.get(`[data-download-missing="${platform}"]`).hidden, false);
  }
  assert.equal(h.calls.length, 1);
});
for (const scenario of [
  { name: '200', headStatus: 200, expected: false },
  { name: '404', headStatus: 404, expected: true },
  { name: 'wrong length', headStatus: 200, length: '5678', expected: true },
]) test(`versioned APK / IPA availability: ${scenario.name}`, async () => {
  const h = await run(harness({ ...scenario, release: { version, android: artifact('android'), ios: artifact('ios') } }));
  for (const platform of ['android', 'ios']) {
    const link = h.nodes.get(`[data-download="${platform}"]`);
    assert.equal(link.hidden, scenario.expected);
    if (!scenario.expected) {
      assert.equal(link.getAttribute('href'), `/download/${artifact(platform).file}`);
      assert.equal(h.nodes.get(`[data-download-missing="${platform}"]`).hidden, true);
      const details = h.nodes.get(`[data-release-details="${platform}"]`);
      assert.equal(details.querySelector('[data-release-sha]').textContent, 'a'.repeat(64));
      for (const lang of ['zh', 'ms', 'ta', 'en']) vm.runInContext(`apply('${lang}')`, h.context);
      assert.equal(link.hidden, false);
      assert.equal(link.getAttribute('href'), `/download/${artifact(platform).file}`);
    }
  }
});
for (const overrides of [
  { file: '../old.apk' }, { file: `ecoright-${version}-5.aab` }, { file: 'ecoright-latest.apk' },
  { bytes: 0 }, { sha256: 'bad' }, { version: '999.0.0' }, { build: undefined },
]) test(`reject invalid artifact ${JSON.stringify(overrides)}`, async () => {
  const h = await run(harness({ release: { version, android: artifact('android', overrides) } }));
  assert.equal(h.nodes.get('[data-download="android"]').hidden, true);
  assert.equal(h.calls.length, 1);
});
test('IPA requires documented compatible distribution; Android can still be available', async () => {
  const h = await run(harness({ release: { version, android: artifact('android'), ios: artifact('ios', { distribution: 'app-store' }) } }));
  assert.equal(h.nodes.get('[data-download="android"]').hidden, false);
  assert.equal(h.nodes.get('[data-download="ios"]').hidden, true);
});
test('committed download metadata is source-only until real rebuilds are uploaded', () => {
  const release = JSON.parse(readFileSync(new URL('../web/site/assets/releases.json', import.meta.url), 'utf8'));
  assert.equal(release.version, version);
  // Nonempty entries in future releases must satisfy the same contract.
  const h = harness();
  for (const platform of ['android', 'ios']) if (release[platform] !== null) {
    assert.equal(vm.runInContext(`validArtifact(${JSON.stringify(release[platform])}, '${platform}', '${version}')`, h.context), true);
  }
});
