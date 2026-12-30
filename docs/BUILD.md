# Build from public source

[Website](https://ecoright.net) · [GitHub](https://github.com/HossenCai/EcoRight) ·
[Release checklist](RELEASE_CHECKLIST.md) · [Automated release workflow](RELEASE_WORKFLOW.md).

These are reproducible entry points, not recorded build results. Do not run
native signing, cloud jobs, installation, deployment or uploads without explicit
authorization. Use a disposable validation copy, not the pristine source export.

## Toolchain and configuration

- Rust 1.88+ / Cargo, Python 3.9+, Git; use committed `Cargo.lock` (`--locked`).
- Node 22.13+ (22.x LTS), or the supported range in the mobile `package.json`;
  npm and its committed lockfile (`npm ci`). Web is plain HTML/CSS/JS.
- Web packaging: Bash, Node, zip/unzip and SHA-256 tooling.
- Android: compatible JDK, Android SDK/build-tools, Gradle wrapper and release
  keystore. Set `JAVA_HOME`/`ANDROID_HOME` as appropriate. Expo/Gradle specifies
  native SDK versions; generated `android/` is not authoritative source.
- Native iOS: a macOS/Xcode/iOS runtime compatible with Expo SDK 58 / RN 0.88,
  CocoaPods and the relevant Apple developer certificates/profiles. An older Mac
  that exports JavaScript is not thereby capable of producing an IPA.

Copy `.env.example` to a local `.env` for API work; configure `ADMIN_TOKEN` and a
vision endpoint, or use mock mode. Never embed backend/model secrets in mobile
`EXPO_PUBLIC_*` variables: those values are public bundle contents. Mobile release
builds require the intended HTTPS `EXPO_PUBLIC_API_BASE` and privacy URL.
Review `app.config.js` and the selected `eas.json` profile. Forks must choose their
own identifiers, service endpoints, privacy/operator information and branding.

```bash
python3 -B scripts/project-version.py check
python3 -B scripts/project-version.py get
python3 -B scripts/project-version.py get --field android-code
(cd mobile/ecoright-mobile && npm ci && npm run typecheck)
```

`Cargo.toml` workspace version is authoritative. A deliberate future release uses
`project-version.py set VERSION [--android-code N]` to synchronize first-party
versions; do not bump dependencies or hand-edit native Gradle. For this release,
Android code is 5 unless a higher distributed code requires raising it. iOS keeps
EAS remote numbering and `autoIncrement`; do not invent/reset a remote number.

## Explicit build targets

Run from the repository root. The wrapper has no default all-platform action,
does not increment versions and never deploys, installs or uploads.

```bash
scripts/build-public.sh api
scripts/build-public.sh web --out /absolute/path/to/artifacts
scripts/build-public.sh android --apk --api-base https://app.ecoright.net
scripts/build-public.sh android --aab --api-base https://app.ecoright.net
scripts/build-public.sh ios-export --out /absolute/path/to/ios-js-export
```

| Target | Output / meaning |
| --- | --- |
| `api` | `cargo build --locked --release -p ecoright-api`; `target/release/ecoright-api` (or `CARGO_TARGET_DIR`) |
| `web` | `release-web.sh`; ZIP, SHA-256 and manifest under `builds/` by default, or `--out` directory |
| `android` | `android-build.sh`; signed APK/AAB under `mobile/ecoright-mobile/builds/` |
| `ios-export` | JS/resources under `builds/ios-export-VERSION` by default; **not an IPA** |
| `ios-simulator` | Prints the explicit local simulator command; does not execute a native build |

The Web ZIP keeps the `web/` prefix and the five project license/notice files at
its root. It includes admin assets; do not serve the whole ZIP as the public
consumer nginx root. Preserve existing consumer/admin/website route separation.

For Android signing, actual native metadata, `--no-prebuild` stale-project guards
and real-device checks, see [ANDROID_RELEASE.md](ANDROID_RELEASE.md).

## iOS: native archive / IPA, explicitly separate

A local simulator build can be started on a supported Mac, from
`mobile/ecoright-mobile`, with `npx expo run:ios`. It is not a signed device IPA.
For a device archive/export, first install dependencies and choose the intended
signing team, bundle ID, profile and a build number appropriate to the publisher's
existing sequence. EAS remote numbers are not reset by a local archive.

```bash
cd mobile/ecoright-mobile
export EXPO_PUBLIC_API_BASE=https://app.ecoright.net
export EXPO_PUBLIC_PRIVACY_URL=https://app.ecoright.net/privacy
export EAS_BUILD_PROFILE=production
npx expo prebuild --platform ios
# Substitute the workspace/scheme actually generated; do not guess if different.
xcodebuild -list -workspace ios/EcoRight.xcworkspace
xcodebuild -workspace ios/EcoRight.xcworkspace -scheme EcoRight \
  -configuration Release -destination 'generic/platform=iOS' \
  -archivePath /absolute/path/to/EcoRight.xcarchive \
  CURRENT_PROJECT_VERSION=<approved-build-number> archive
xcodebuild -exportArchive -archivePath /absolute/path/to/EcoRight.xcarchive \
  -exportPath /absolute/path/to/ipa-output \
  -exportOptionsPlist /absolute/path/to/reviewed-ExportOptions.plist
```

Set the archive's build number explicitly and confirm `MARKETING_VERSION=0.1.0`
in the generated project and final IPA. Use Xcode's export UI to create/review
`ExportOptions.plist` for the intended current distribution method, signing team
and profile mapping; there is no universal export-options file or automatic
permission to create certificates. Do not commit signing material.

Alternatively, explicitly authorize an EAS cloud build (not run by the wrapper):

```bash
cd mobile/ecoright-mobile
npx eas-cli@latest login
npx eas-cli@latest init  # create/link your own project, only when needed
npx eas-cli@latest build --profile preview --platform ios
# Store/TestFlight workflow instead:
npx eas-cli@latest build --profile production --platform ios
```

Review profile endpoints before building; preview may target a LAN server.
For ad-hoc testing, register devices before building so their UDIDs enter the
profile. Retain EAS `appVersionSource: remote` / iOS `autoIncrement` and inspect
the downloaded IPA's actual `CFBundleVersion`.

**An ordinary IPA cannot be installed on arbitrary iPhones.** Ad-hoc/development
builds require eligible registered devices, valid certificates/provisioning,
possibly Developer Mode, and an approved installation method. Profiles expire.
Store-signed IPAs are for App Store Connect/TestFlight, not website sideloading;
enterprise distribution is restricted to eligible organizational use. Do not
claim an App Store/TestFlight channel exists before it has actually been created.

## Mobile artifact handoff

Check one exact newly built APK/IPA, not an old binary renamed to `0.1.0`:

```bash
python3 -B scripts/check-mobile-artifact.py /absolute/path/to/new.apk \
  --expected-version 0.1.0 --expected-build 5 --write-sidecars --json
python3 -B scripts/check-mobile-artifact.py /absolute/path/to/new.ipa \
  --expected-version 0.1.0 --expected-build <actual-ios-build> \
  --distribution ad-hoc --write-sidecars --json
```

Use the approved Android code if higher than 5. The inspector reads APK metadata
via Android tooling, AAB via bundletool, and IPA `Payload/*.app/Info.plist`;
it emits `version`, `build`, `file` (basename), `bytes`, `sha256`, `platform` and
`package`, with IPA distribution/installation guidance. `--sha256 HASH` compares
an expected digest. Review actual `versionName`/`versionCode` or
`CFBundleShortVersionString`/`CFBundleVersion`; filename and source settings are
not package evidence. Sidecars are generated from inspected bytes, not proof
of code-signing or source provenance.

Separately verify APK `apksigner --print-certs` (and AAB `jarsigner`), and inspect
IPA code signing, entitlements, embedded provisioning profile, team, devices,
expiry and installation eligibility on a supported Mac. The IPA `--distribution`
value is a declaration, not cryptographic verification. Profiles contain device
identifiers: do not publish them as metadata. Perform actual device tests.

Rename only after inspection to a version/build-specific name such as
`ecoright-0.1.0-5.apk` and `ecoright-0.1.0-<ios-build>.ipa`, then regenerate sidecars
so `file` matches. Record exact bytes, SHA-256, source revision, build method,
certificate identity and test scope. Upload the **same verified bytes** to the
GitHub Release and website download volume; retrieve both copies and compare
SHA-256 before enabling downloads.

`web/site/assets/releases.json` starts with version `0.1.0`, `android: null`,
`ios: null`. Only after verification, set each applicable entry with `version`,
`build`, basename `file`, `bytes`, `sha256`; iOS also needs `distribution` and
accurate `installation` instructions. The website accepts ad-hoc/development
IPA descriptions, not unrestricted IPA/store claims. Website URLs use
`/download/<versioned-file>`; GitHub points to the `v0.1.0` release page once
published. Do not expose missing attachments, assume HEAD 200 proves version,
or reuse a previous package's size/hash. The manifest is source configuration, not
a dynamic file in the downloads volume: after uploading binaries, update this
manifest and rebuild the Web image to enable links. Keep downloads disabled
until the rebuilt website and retrieved artifacts have been checked.
