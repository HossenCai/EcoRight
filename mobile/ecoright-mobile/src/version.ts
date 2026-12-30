import Constants from 'expo-constants';
import app from '../app.json';

/** Same version for settings and API telemetry, including non-Expo test hosts. */
export const APP_VERSION = Constants.expoConfig?.version || app.expo.version;
