/**
 * Dynamic Expo config.
 *
 * `app.json` holds the static configuration. This file only adds the iOS
 * transport-security exceptions that local development needs, and makes sure
 * they are absent from store builds:
 *
 * - Development and internal preview builds talk to the API over plain HTTP on
 *   a LAN address (or `10.0.2.2` from the Android emulator), which App
 *   Transport Security blocks unless an exception is present.
 * - Production builds use the HTTPS endpoint baked in by `eas.json`, so they
 *   must not carry `NSAllowsArbitraryLoads`. App Review treats a blanket ATS
 *   exception as a red flag, and there is no reason to ship one.
 *
 * EAS sets `EAS_BUILD_PROFILE` for every build. A local `expo prebuild` without
 * it is treated as development; set `EAS_BUILD_PROFILE=production` when
 * producing a release build outside EAS.
 */
module.exports = ({ config }) => {
  const profile = process.env.EAS_BUILD_PROFILE || '';
  const isStoreBuild = profile === 'production';

  if (isStoreBuild) {
    // A store build with a placeholder endpoint or privacy URL would ship a
    // broken app or a dead policy link, and both are review blockers. Fail the
    // build instead of discovering it in App Review.
    for (const key of ['EXPO_PUBLIC_API_BASE', 'EXPO_PUBLIC_PRIVACY_URL']) {
      const value = process.env[key] || '';
      if (!value || value.includes('REPLACE_WITH')) {
        throw new Error(
          `${key} must be set to the production HTTPS URL before a store build (see docs/STORE_RELEASE.md)`,
        );
      }
      if (!value.startsWith('https://')) {
        throw new Error(`${key} must use https:// in a store build`);
      }
    }
  }

  const infoPlist = { ...(config.ios?.infoPlist || {}) };

  if (isStoreBuild) {
    delete infoPlist.NSAppTransportSecurity;
    delete infoPlist.NSLocalNetworkUsageDescription;
  } else {
    infoPlist.NSAppTransportSecurity = { NSAllowsArbitraryLoads: true };
    infoPlist.NSLocalNetworkUsageDescription =
      'EcoRight sends your photo to the classification server on your local network.';
  }

  return {
    ...config,
    ios: {
      ...config.ios,
      infoPlist,
    },
  };
};
