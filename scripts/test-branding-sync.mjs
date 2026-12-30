#!/usr/bin/env node
/** Offline branding-sync regressions; renders images only, never builds native apps. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtemp, mkdir, readFile, writeFile, rm, stat } from 'node:fs/promises';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const script = path.join(root, 'scripts/sync-mobile-branding.cjs');
const appDir = path.join(root, 'mobile/ecoright-mobile');
const run = (dir, ...args) => spawnSync(process.execPath, [script, '--android-dir', dir, ...args], {
  encoding: 'utf8', timeout: 120000,
});
let rendererAvailable = true;
try { createRequire(import.meta.url).resolve('@expo/image-utils', { paths: [appDir] }); }
catch { rendererAvailable = false; }

async function fixture(dir) {
  const res = path.join(dir, 'app/src/main/res');
  await mkdir(path.join(res, 'values'), { recursive: true });
  await mkdir(path.join(res, 'drawable'), { recursive: true });
  await writeFile(path.join(res, 'values/colors.xml'), '<resources><color name="iconBackground">#000000</color><color name="splashscreen_background">#FFFFFF</color><color name="custom">#123456</color></resources>');
  await writeFile(path.join(res, 'values/styles.xml'), '<resources><style name="AppTheme"><item name="android:windowBackground">@drawable/splashscreen_logo</item><item name="custom">keep</item></style></resources>');
  await writeFile(path.join(res, 'drawable/ic_launcher_background.xml'), '<layer-list xmlns:android="http://schemas.android.com/apk/res/android"><item android:drawable="@color/splashscreen_background"/><item><bitmap android:gravity="center" android:src="@drawable/splashscreen_logo"/></item></layer-list>');
  return res;
}

function verifyPNG(data, size) {
  assert.equal(data.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
  assert.equal(data.readUInt32BE(16), size);
  assert.equal(data.readUInt32BE(20), size);
}

test('absent native project is skipped without creating it', async () => {
  const temp = await mkdtemp(path.join(os.tmpdir(), 'ecoright-branding-'));
  try {
    const absent = path.join(temp, 'android');
    for (const args of [[], ['--check']]) {
      const result = run(absent, ...args);
      assert.equal(result.status, 0, result.stderr);
      assert.match(result.stdout, /absent; skipped/);
      await assert.rejects(stat(absent), { code: 'ENOENT' });
    }
  } finally { await rm(temp, { recursive: true, force: true }); }
});

test('native sync generates all densities, preserves customizations and detects overwritten images', {
  skip: rendererAvailable ? false : 'Install mobile dependencies for the local image renderer',
}, async () => {
  const temp = await mkdtemp(path.join(os.tmpdir(), 'ecoright-branding-'));
  try {
    const res = await fixture(temp);
    const first = run(temp);
    assert.equal(first.status, 0, first.stderr);
    assert.match(first.stdout, /20 density images, 20 rendered/);
    for (const [density, scale] of [['mdpi', 1], ['hdpi', 1.5], ['xhdpi', 2], ['xxhdpi', 3], ['xxxhdpi', 4]]) {
      for (const [name, size] of [
        [`mipmap-${density}/ic_launcher.webp`, 48 * scale],
        [`mipmap-${density}/ic_launcher_round.webp`, 48 * scale],
        [`mipmap-${density}/ic_launcher_foreground.webp`, 108 * scale],
        [`drawable-${density}/splashscreen_logo.png`, 288 * scale],
      ]) verifyPNG(await readFile(path.join(res, name)), size);
    }
    assert.match(await readFile(path.join(res, 'values/colors.xml'), 'utf8'), /<color name="custom">#123456<\/color>/);
    const styles = await readFile(path.join(res, 'values/styles.xml'), 'utf8');
    assert.match(styles, /@drawable\/ic_launcher_background/);
    assert.match(styles, /<item name="custom">keep<\/item>/);
    const cache = path.join(temp, '.ecoright-branding-cache.json');
    const before = await readFile(cache);
    const clean = run(temp, '--check');
    assert.equal(clean.status, 0, clean.stderr);
    assert.match(clean.stdout, /0 rendered, 0 files stale/);
    assert.deepEqual(await readFile(cache), before);
    const icon = path.join(res, 'mipmap-mdpi/ic_launcher.webp');
    const expected = await readFile(icon);
    await writeFile(icon, 'overwritten by prebuild');
    const stale = run(temp, '--check');
    assert.notEqual(stale.status, 0);
    assert.match(stale.stderr, /native branding resources need synchronization/);
    assert.equal(await readFile(icon, 'utf8'), 'overwritten by prebuild');
    assert.deepEqual(await readFile(cache), before);
    const fixed = run(temp);
    assert.equal(fixed.status, 0, fixed.stderr);
    assert.match(fixed.stdout, /1 rendered, 1 files updated/);
    assert.deepEqual(await readFile(icon), expected);
  } finally { await rm(temp, { recursive: true, force: true }); }
});

test('normal generation and Android build paths invoke branding sync', async () => {
  const generator = await readFile(path.join(root, 'scripts/generate-icons.sh'), 'utf8');
  assert.match(generator, /node "\$ROOT\/scripts\/sync-mobile-branding\.cjs"/);
  assert.match(generator, /"\$PYTHON" -I "\$ROOT\/scripts\/sync-web-branding\.py"/);
  const build = await readFile(path.join(root, 'scripts/android-build.sh'), 'utf8');
  const sync = build.indexOf('node "$ROOT/scripts/sync-mobile-branding.cjs"');
  assert.ok(sync > build.indexOf('if [[ "$NO_PREBUILD" -eq 0 ]]'));
  assert.ok(sync < build.indexOf('./gradlew'));
  const { scripts } = JSON.parse(await readFile(path.join(appDir, 'package.json'), 'utf8'));
  assert.equal(scripts.preandroid, 'node ../../scripts/sync-mobile-branding.cjs');
});
