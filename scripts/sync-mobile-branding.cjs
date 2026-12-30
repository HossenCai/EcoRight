#!/usr/bin/env node
// Sync only branding resources in an EXISTING Android project. No prebuild,
// installs, network, Gradle, signing changes or iOS native directory creation.
// Uses the same local image renderer and density sizes as Expo prebuild.
// Usage: node scripts/sync-mobile-branding.cjs [--check] [--android-dir <dir>]
const fs = require('node:fs/promises');
const path = require('node:path');
const { createHash } = require('node:crypto');
const sha256 = data => createHash('sha256').update(data).digest('hex');

const root = path.resolve(__dirname, '..');
const appDir = path.join(root, 'mobile/ecoright-mobile');
let androidDir = path.join(appDir, 'android');
let check = false;
for (let i = 2; i < process.argv.length; i++) {
  const arg = process.argv[i];
  if (arg === '--check') check = true;
  else if (arg === '--android-dir' && process.argv[i + 1]) androidDir = path.resolve(process.argv[++i]);
  else throw new Error(`Unknown or incomplete argument: ${arg}`);
}
const densities = [['mdpi', 1], ['hdpi', 1.5], ['xhdpi', 2], ['xxhdpi', 3], ['xxxhdpi', 4]];

function pngSize(data, name, expectedSize, expectedType) {
  if (data.length < 33 || !data.subarray(0, 8).equals(Buffer.from('89504e470d0a1a0a', 'hex')) ||
      data.toString('ascii', 12, 16) !== 'IHDR' || data.readUInt32BE(16) !== expectedSize ||
      data.readUInt32BE(20) !== expectedSize || data[24] !== 8 ||
      (expectedType !== undefined && data[25] !== expectedType)) {
    throw new Error(`Invalid PNG size/colour type: ${name} (expected ${expectedSize}x${expectedSize})`);
  }
}

async function main() {
  try {
    if (!(await fs.stat(androidDir)).isDirectory()) throw new Error(`${androidDir} is not a directory`);
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
    console.log('==> Android native directory absent; skipped (no native directories created)');
    return;
  }
  const res = path.join(androidDir, 'app/src/main/res');
  if (!(await fs.stat(res)).isDirectory()) throw new Error(`Missing Android resources: ${res}`);
  const { expo } = JSON.parse(await fs.readFile(path.join(appDir, 'app.json'), 'utf8'));
  const adaptive = expo.android?.adaptiveIcon;
  const splash = { ...expo.splash, ...expo.android?.splash };
  // Keep this scoped to the current colour-backed adaptive icon configuration.
  // Fail rather than silently ignore newly introduced image/dark-mode variants.
  if (!adaptive || adaptive.backgroundImage || adaptive.monochromeImage || splash.dark || splash.resizeMode !== 'contain') {
    throw new Error('Unsupported branding variant; update this synchronizer for the new Expo configuration');
  }
  const inputs = [
    [expo.android?.icon || expo.icon, 2],
    [adaptive.foregroundImage, 6],
    [splash.image, 6],
  ];
  const sources = [];
  for (const [name, type] of inputs) {
    if (typeof name !== 'string' || !name.startsWith('./assets/')) throw new Error(`Expected local asset: ${name}`);
    const filename = path.resolve(appDir, name);
    if (!filename.startsWith(path.join(appDir, 'assets') + path.sep)) throw new Error(`Asset outside assets/: ${name}`);
    pngSize(await fs.readFile(filename), name, 1024, type);
    sources.push(filename);
  }
  for (const color of [adaptive.backgroundColor, splash.backgroundColor]) {
    if (!/^#[0-9a-f]{6}$/i.test(color || '')) throw new Error(`Expected RGB background colour: ${color}`);
  }
  let generateImageAsync;
  try {
    ({ generateImageAsync } = require(require.resolve('@expo/image-utils', { paths: [appDir] })));
  } catch (error) {
    throw new Error('Local @expo/image-utils is required; install the mobile dependencies separately', { cause: error });
  }

  // A cache avoids re-rendering on normal builds, but never trusts just the
  // source fingerprint: prebuild or a manual edit may have replaced the output.
  const cachePath = path.join(androidDir, '.ecoright-branding-cache.json');
  const rendererEntry = require.resolve('@expo/image-utils', { paths: [appDir] });
  const fingerprint = sha256(Buffer.concat(await Promise.all([
    __filename, path.join(appDir, 'app.json'), ...sources,
    path.resolve(path.dirname(rendererEntry), '../package.json'),
  ].map(filename => fs.readFile(filename)))));
  let cache;
  try { cache = JSON.parse(await fs.readFile(cachePath, 'utf8')); } catch (error) {
    if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) throw error;
  }

  // Stage every rendered buffer and XML edit before changing any native file.
  const outputs = new Map();
  const imageHashes = {};
  let rendered = 0;
  for (const [density, scale] of densities) {
    for (const [name, src, size, round] of [
      [`mipmap-${density}/ic_launcher.webp`, sources[0], 48 * scale, false],
      [`mipmap-${density}/ic_launcher_round.webp`, sources[0], 48 * scale, true],
      [`mipmap-${density}/ic_launcher_foreground.webp`, sources[1], 108 * scale, false],
      [`drawable-${density}/splashscreen_logo.png`, sources[2], 288 * scale, false],
    ]) {
      let source;
      if (cache?.fingerprint === fingerprint && cache.images?.[name]) {
        try {
          const existing = await fs.readFile(path.join(res, name));
          if (sha256(existing) === cache.images[name]) source = existing;
        } catch (error) { if (error.code !== 'ENOENT') throw error; }
      }
      const reused = !!source;
      if (!source) {
        ({ source } = await generateImageAsync({ projectRoot: appDir }, {
          src, width: size, height: size, resizeMode: 'contain',
          backgroundColor: round ? adaptive.backgroundColor : 'transparent',
          ...(round ? { borderRadius: size / 2 } : {}),
        }));
        rendered++;
      }
      // Expo's renderer emits PNG bytes even for its .webp launcher names.
      // Preserve those names to replace (not duplicate) the existing resources.
      pngSize(source, name, size);
      outputs.set(name, source);
      imageHashes[name] = sha256(source);
      console.log(`  ${name}: ${size}x${size} — ${reused ? 'hash' : 'render'} verified`);
    }
  }

  const colorsName = 'values/colors.xml';
  let colors = await fs.readFile(path.join(res, colorsName), 'utf8');
  for (const [name, value] of [['iconBackground', adaptive.backgroundColor], ['splashscreen_background', splash.backgroundColor]]) {
    const pattern = new RegExp(`(<color\\b[^>]*\\bname=["']${name}["'][^>]*>)[^<]*(</color>)`, 'g');
    const matches = [...colors.matchAll(pattern)];
    if (matches.length !== 1) throw new Error(`Expected one ${name} colour in ${colorsName}`);
    colors = colors.replace(pattern, (_, open, close) => open + value + close);
  }
  outputs.set(colorsName, Buffer.from(colors));

  // The SDK template can use the logo directly as windowBackground, stretching
  // it to fill the screen. Reuse its existing centred, colour-backed layer list.
  const stylesName = 'values/styles.xml';
  let styles = await fs.readFile(path.join(res, stylesName), 'utf8');
  if (/<item\s+name="android:windowBackground">@drawable\/splashscreen_logo<\/item>/.test(styles)) {
    const background = await fs.readFile(path.join(res, 'drawable/ic_launcher_background.xml'), 'utf8');
    if (!background.includes('@color/splashscreen_background') || !background.includes('@drawable/splashscreen_logo')) {
      throw new Error('Expected the existing colour-backed splash layer list');
    }
    styles = styles.replace(/(<item\s+name="android:windowBackground">)@drawable\/splashscreen_logo(<\/item>)/g,
      '$1@drawable/ic_launcher_background$2');
    outputs.set(stylesName, Buffer.from(styles));
  }

  let changed = 0;
  for (const [name, data] of outputs) {
    const target = path.join(res, name);
    let current;
    try { current = await fs.readFile(target); } catch (error) { if (error.code !== 'ENOENT') throw error; }
    if (current?.equals(data)) continue;
    changed++;
    if (check) console.error(`  stale or missing: ${name}`);
    else {
      await fs.mkdir(path.dirname(target), { recursive: true });
      await fs.writeFile(target, data);
    }
  }
  if (check && changed) throw new Error(`${changed} native branding resources need synchronization`);
  if (!check) {
    const state = JSON.stringify({ fingerprint, images: imageHashes }, null, 2) + '\n';
    await fs.writeFile(cachePath, state);
  }
  console.log(`==> Android branding ${check ? 'verified' : 'synchronized'}: 20 density images, ${rendered} rendered, ${changed} files ${check ? 'stale' : 'updated'}`);
}
main().catch(error => { console.error(`error: ${error.message}`); process.exitCode = 1; });
