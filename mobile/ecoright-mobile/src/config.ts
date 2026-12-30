/**
 * Build-time public configuration.
 *
 * Expo inlines `EXPO_PUBLIC_*` variables into the bundle, so these values are
 * fixed per build profile (see `eas.json`). The privacy policy URL must be a
 * publicly reachable HTTPS page: both stores require one, and the in-app
 * consent prompt links to it.
 */
const privacyUrl = process.env.EXPO_PUBLIC_PRIVACY_URL?.trim() || '';

export const PRIVACY_URL = privacyUrl;

/** False in local development, where the privacy page is not deployed. */
export const PRIVACY_URL_CONFIGURED = PRIVACY_URL.length > 0;
