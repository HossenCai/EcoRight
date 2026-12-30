# Android release builds

Use [BUILD.md](BUILD.md) for the shared toolchain and
[RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) before distribution. Commands below
are instructions, not a claim that v0.1.0 has been built or installed.

## Signing identity

A release APK needs the publisher's release key. Backend `.env` secrets do not
belong in the app; `EXPO_PUBLIC_*` values are public and embedded in JavaScript.

If no release key exists, generate it once, from the repository root:

```bash
scripts/android-init-keystore.sh
```

The keystore and `keystore.properties` live in
`mobile/ecoright-mobile/.credentials/` (ignored). Do not overwrite an existing
publisher key. Encrypt and back up the key and passwords offline, verify that
the backup can be read, and never include them in source exports or logs.
`plugins/withReleaseSigning.js` injects signing configuration during prebuild;
do not hand-edit generated Gradle files.

For Play App Signing, distinguish the upload key from Google's app-signing key.
A sideload APK and a Play-installed app may use different certificates: verify
update compatibility instead of assuming that the same package name suffices.

## Version and build

The workspace version is authoritative and checked across first-party clients.
For this source release, `versionName` must be `0.1.0`, and local Android
`versionCode` starts at **5**. If any package with a higher code has already been
distributed, choose a code higher than every distributed/uploaded one. Do not
reset code when resetting the user-visible version.

```bash
python3 -B scripts/project-version.py check
python3 -B scripts/project-version.py get --field android-code
# Explicit version/code change only after deciding the next release:
# python3 -B scripts/project-version.py set 0.1.0 --android-code 5
scripts/build-public.sh android --apk --api-base https://app.ecoright.net
scripts/build-public.sh android --aab --api-base https://app.ecoright.net
```

Local Android requires Node/npm dependencies, JDK and the SDK/build-tools selected
by Expo/Gradle, including `aapt2`, `apksigner`, `adb`. Set `JAVA_HOME` and
`ANDROID_HOME` explicitly when discovery cannot locate them. Production builds
must use HTTPS. LAN-only testing may use the underlying
`scripts/android-build.sh --apk --allow-cleartext --api-base http://<lan-host>:3006`;
never publish that package as production.

The wrapper does not install, upload or increment versions. The Android helper
regenerates the native project; `--no-prebuild` must reject stale native versions
rather than label an old package using `app.json`. Generated `android/`, build
outputs and `.credentials/` stay ignored.

## Inspect the exact artifact

Use a single explicit filename, never an ambiguous wildcard selecting an older
package. APK output is under `mobile/ecoright-mobile/builds/`, with the actual
version and code in its filename. Verify independently:

```bash
APK=/absolute/path/to/ecoright-0.1.0-5-release-<stamp>.apk
"$ANDROID_HOME/build-tools/<installed-version>/aapt2" dump badging "$APK"
"$ANDROID_HOME/build-tools/<installed-version>/apksigner" verify --print-certs "$APK"
shasum -a 256 "$APK"
```

Expect package `com.ecoright.mobile` (or your approved fork ID),
`versionName='0.1.0'`, and the approved `versionCode` (5 or higher). Confirm the
certificate SHA-256 matches the intended publisher key, not `Android Debug`,
and the release JS bundle is embedded. A valid signature alone does not prove
that this is the intended source or endpoint.

AAB is a Play upload format, not an installable APK. Verify its manifest with
bundletool and its JAR signature with `jarsigner`; `apksigner` does not verify
AAB. Use bundletool/Play internal testing to validate device-specific APKs.

Test the signed APK on a real device with Metro/Expo Go stopped: launch, camera,
photo picker, classification, follow-up, history, deletion, consent withdrawal,
permissions, offline errors and Settings version. `adb install -r "$APK"` is an
explicit installation step; do not uninstall an existing app without considering
loss of local data/session access. Signature mismatch blocks in-place updates.

Publish the same verified APK bytes to GitHub Release and website downloads,
with bytes/SHA-256 and metadata. See [BUILD.md](BUILD.md#mobile-artifact-handoff).
