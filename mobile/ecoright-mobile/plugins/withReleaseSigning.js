/**
 * Expo config plugin: sign the Android release build with our own keystore.
 *
 * `android/` is a generated directory (expo prebuild recreates it), so any
 * hand-edit of android/app/build.gradle is lost on the next prebuild. This
 * plugin is applied every time prebuild runs, which keeps signing reproducible.
 *
 * Credentials live in `mobile/ecoright-mobile/.credentials/keystore.properties`
 * (git-ignored, chmod 600). The Gradle code generated here reads that file at
 * BUILD time — no password is ever written into android/ or into git.
 *
 * If the properties file is missing (fresh clone, CI without secrets), the
 * release build falls back to the debug keystore so the project still builds;
 * `scripts/android-build.sh` refuses to ship such an APK.
 *
 * Generate the keystore once with:
 *   scripts/android-init-keystore.sh
 */
const { withAppBuildGradle } = require('expo/config-plugins');

const PROPERTIES_LOADER = `
// --- EcoRight release signing (added by plugins/withReleaseSigning.js) ---
def releaseKeystoreProperties = new Properties()
def releaseKeystorePropertiesFile = rootProject.file("../.credentials/keystore.properties")
if (releaseKeystorePropertiesFile.exists()) {
    releaseKeystorePropertiesFile.withInputStream { releaseKeystoreProperties.load(it) }
}
def hasReleaseKeystore = releaseKeystorePropertiesFile.exists()
// --- end EcoRight release signing ---
`;

const SIGNING_CONFIGS = `    signingConfigs {
        debug {
            storeFile file('debug.keystore')
            storePassword 'android'
            keyAlias 'androiddebugkey'
            keyPassword 'android'
        }
        release {
            if (hasReleaseKeystore) {
                storeFile rootProject.file("../" + releaseKeystoreProperties['storeFile'])
                storePassword releaseKeystoreProperties['storePassword']
                keyAlias releaseKeystoreProperties['keyAlias']
                keyPassword releaseKeystoreProperties['keyPassword']
            }
        }
    }
`;

const ORIGINAL_SIGNING_CONFIGS = `    signingConfigs {
        debug {
            storeFile file('debug.keystore')
            storePassword 'android'
            keyAlias 'androiddebugkey'
            keyPassword 'android'
        }
    }
`;

// Expo's template comment + the release buildType's debug signing line.
const ORIGINAL_RELEASE_SIGNING = `            // Caution! In production, you need to generate your own keystore file.
            // see https://reactnative.dev/docs/signed-apk-android.
            signingConfig signingConfigs.debug`;

const RELEASE_SIGNING = `            // Signed with .credentials/keystore.properties when present,
            // otherwise the debug keystore (local builds only).
            signingConfig hasReleaseKeystore ? signingConfigs.release : signingConfigs.debug`;

function withReleaseSigning(config) {
  return withAppBuildGradle(config, (cfg) => {
    if (cfg.modResults.language !== 'groovy') {
      throw new Error('withReleaseSigning: android/app/build.gradle is not Groovy — update the plugin.');
    }

    let gradle = cfg.modResults.contents;

    if (gradle.includes('EcoRight release signing')) {
      return cfg; // already applied (prebuild can run twice)
    }

    // 1. Loader, placed just above the `android {` block.
    const androidBlock = /\nandroid \{/;
    if (!androidBlock.test(gradle)) {
      throw new Error('withReleaseSigning: could not find the `android {` block in android/app/build.gradle.');
    }
    gradle = gradle.replace(androidBlock, `\n${PROPERTIES_LOADER}\nandroid {`);

    // 2. Add the release signingConfig next to the debug one.
    if (!gradle.includes(ORIGINAL_SIGNING_CONFIGS)) {
      throw new Error('withReleaseSigning: could not find Expo\'s signingConfigs block — template changed?');
    }
    gradle = gradle.replace(ORIGINAL_SIGNING_CONFIGS, SIGNING_CONFIGS);

    // 3. Point the release buildType at it.
    if (!gradle.includes(ORIGINAL_RELEASE_SIGNING)) {
      throw new Error('withReleaseSigning: could not find the release buildType signingConfig line — template changed?');
    }
    gradle = gradle.replace(ORIGINAL_RELEASE_SIGNING, RELEASE_SIGNING);

    cfg.modResults.contents = gradle;
    return cfg;
  });
}

module.exports = withReleaseSigning;
