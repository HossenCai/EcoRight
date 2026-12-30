# Release checklist

First public baseline: [v0.1.0](release/v0.1.0/README.md).
[Website](https://ecoright.net) · [GitHub](https://github.com/HossenCai/EcoRight).
Unchecked items are gates, not implied successes. Record commands, date, source
revision, environment and actual outcome for each release.

## 1. Review the source

- [ ] `python3 -B scripts/project-version.py check` succeeds. API/Web/mobile/site
  versions agree with workspace `Cargo.toml`; README names the current version.
- [ ] Android local code is 5 for this release, or higher than every previously
  distributed/uploaded code. Preserve EAS remote iOS numbering/autoIncrement.
- [ ] Review licenses: code MIT OR Apache-2.0, content CC BY 4.0, trademarks
  separate; check content/asset rights and third-party notices.
- [ ] Review endpoint/policy/operator details, generated permissions, consent,
  operational-history retention, deletion and all enabled model processors.
- [ ] Run `python3 -B scripts/check-public-source.py` on tracked source before
  export; exclusions must not weaken the credential scan.
- [ ] Public docs have no stale release links, unrelated commit references or
  references to export-excluded material; required release tools remain present.

## 2. Regression gate (disposable validation copy)

Requires Rust 1.88+, Python 3.9+, supported Node/npm and localhost socket access.
Install audit tools separately. These commands do not authorize deployment,
cloud signing, native installs or publication:

```bash
python3 -B scripts/project-version.py check
python3 -B scripts/check-public-source.py --directory .
(cd mobile/ecoright-mobile && npm ci)
cargo test --workspace --locked
cargo build --locked -p ecoright-api
python3 -B scripts/test-api.py
python3 -B scripts/test-web-server.py
python3 -B scripts/test-vps-deploy.py
python3 -B scripts/test-vps-docker-deploy.py
python3 -B scripts/test-release-compliance.py
python3 -B scripts/test-public-source.py
python3 -B scripts/test-public-tree.py
python3 -B scripts/test-project-version.py
python3 -B scripts/test-mobile-artifact.py
node --check web/assets/app.js
node --check web/admin/admin.js
node --test scripts/test-web-api-base.mjs
node --test scripts/test-session-isolation.mjs
node --test scripts/test-release-security.mjs
node --test scripts/test-site-release.mjs
scripts/build-public.sh web --out /absolute/path/to/validation-artifacts
cargo audit --deny unsound --deny yanked
(cd mobile/ecoright-mobile && npm audit && npm run typecheck)
(cd mobile/ecoright-mobile && npx expo export --platform ios --platform android \
  --output-dir /absolute/path/to/validation-expo-export)
```

- [ ] Run the current CI's added version/public-tree/website regressions as well.
  A failed or unavailable check stays failed/unexecuted, not waived by old results.
- [ ] Inspect Web ZIP version, checksum/manifest and five root license/notice files.
- [ ] Check website default HTML and EN/ZH/MS/TA navigation, source links,
  no-artifact/404/network-failure states, narrow-screen wrapping and keyboard access.
- [ ] Real Docker API **and** Web image builds and native installs are separate
  gates. Static deploy checks / Expo exports do not certify them.

## 3. Approved commit, export and independent verification

- [ ] User reviewed and authorized this round's commit. Do not commit just to
  satisfy the exporter's clean-tree rule.
- [ ] Export only clean committed HEAD to a new external directory with
  `python3 -B scripts/export-public-source.py /absolute/path/to/EcoRight-public --release-contract`.
- [ ] Check that exact export with source/public-tree checks and
  `gitleaks dir /absolute/path/to/EcoRight-public --redact`.
- [ ] Keep this pristine directory untouched. Make a separate disposable copy for
  `npm ci`, Cargo, JS exports and regression gate above. Do not copy build outputs,
  dependencies or `__pycache__` back. Never repair this using blanket force-add.
- [ ] Review source/required files and export/re-export results. Confirm no hidden
  signing/runtime data. Source scanning does not establish content ownership.
- [ ] With separate approval, run the identity/DCO initializer on the pristine
  export, verify first root commit/main-only/no tags/remotes, then separately
  authorize remote/tag/push. Commands: [OPEN_SOURCE_RELEASE.md](OPEN_SOURCE_RELEASE.md).

## 4. Rebuild and verify mobile packages

Use [BUILD.md](BUILD.md#mobile-artifact-handoff) and
[Android signing](ANDROID_RELEASE.md). This preparation round does not build or
sign native packages; these steps are for the user's subsequent rebuild.

- [ ] APK native `versionName=0.1.0` and approved code (5 or greater); intended
  package, release certificate, embedded JS and HTTPS API/privacy endpoints.
- [ ] IPA `CFBundleShortVersionString=0.1.0`, actual independent
  `CFBundleVersion`, intended bundle ID, code signature, entitlements and profile.
  Preserve EAS remote autoIncrement; do not invent a build number.
- [ ] Generate metadata/bytes/SHA-256 sidecars from the exact artifact with
  `check-mobile-artifact.py`, not from its filename or app.json. Check certificate
  identity separately; declaring IPA distribution does not verify its signature.
- [ ] Test supported real devices without Metro: launch, camera/library, classify,
  follow-up, history/delete, permissions, weak/offline network and consent.
- [ ] Explain IPA registered-device/profile/expiry/Developer Mode restrictions.
  Ordinary IPA files do not install on arbitrary iPhones; store-signed IPA files
  are not general website installers. No fictitious store/TestFlight links.

## 5. Distribution and deployment (separate approval)

For the routine build-to-VPS flow, use the
[automated release workflow](RELEASE_WORKFLOW.md): build with
`scripts/build-public.sh android --apk`, then run `deploy/vps_docker/release.sh`
with the artifact and age recipient. The script performs the checks below and
automatically stages the APK and updates `releases.json`; the manual checklist
remains the review record.

- [ ] Publish the same verified version/build-specific APK/IPA and SHA-256 to the
  approved GitHub Release and website download volume. Retrieve both and compare
  bytes/hashes. Do not rename old packages into a new version.
- [ ] Until then `web/site/assets/releases.json` keeps `android`/`ios` null and
  download controls disabled. Populate only real `version/build/file/bytes/sha256`,
  and IPA `distribution/installation` (only ad-hoc/development for website IPA).
  Update the source manifest and rebuild Web after upload; the downloads volume
  alone does not enable links. Do not infer version from HTTP HEAD 200.
- [ ] Website links to https://github.com/HossenCai/EcoRight; repository links to
  https://ecoright.net. Enable only existing attachments/release pages.
- [ ] Before VPS upgrade, back up config/data/downloads and both old image IDs;
  follow [VPS_UPGRADE.md](release/v0.1.0/VPS_UPGRADE.md). Rebuild API **and** Web,
  preserve port 8086/Tunnel origin, never clear volumes. Tags are not runtime
  version evidence; inspect backend version and Web/site content.
- [ ] Optional store submission follows [STORE_RELEASE.md](STORE_RELEASE.md).

Do not mark native signing, Docker build, VPS deployment, upload, tag, push or
store acceptance complete unless it actually occurred for this release.
