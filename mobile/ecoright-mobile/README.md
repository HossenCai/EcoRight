# EcoRight Mobile App

The Expo / React Native client for EcoRight, built iOS-first and adapted for
Android. It talks directly to the EcoRight API; it does not load the consumer
web app or any admin page.

## Features

- 📷 Camera capture and photo-library selection
- 🤖 Waste classification through `POST /api/classify`
- 🌐 English, 简体中文, Bahasa Melayu and தமிழ்
- 📜 Server-backed history with an offline cache
- 📊 Insights: totals, recyclable share, confidence, category mix, last 7 days
- 👍 Feedback and label corrections attached to `record_id`
- 🔒 Training-consent switch sent with every request
- 🎨 Light / dark / system appearance

## Requirements

- Node.js 18+
- npm
- Expo CLI (or `npx expo`)
- Xcode / iOS Simulator for iOS, Android Studio / emulator for Android
- A running EcoRight API (see the repository root)

## Install

```bash
cd mobile/ecoright-mobile
npm install
npm run typecheck
```

## API configuration

The app calls the **API service**, which defaults to backend port `3006` in
development (or a deployed HTTPS consumer API origin in production). It never
loads the consumer web UI. For Docker deployments, the configured API base may
instead use the nginx consumer entry point (default `8086`, or a custom
`WEB_PORT`), which proxies consumer API routes without opening the admin port.
The native Python static server on `8086` has no API proxy; use `3006` with it.

| Build | Endpoint |
| --- | --- |
| Expo Go / `npm start` | Derived from the Metro host, port `3006` |
| Android emulator | `http://10.0.2.2:3006` |
| iOS simulator | `http://localhost:3006` |
| EAS `preview` | `EXPO_PUBLIC_API_BASE` in `eas.json` |
| EAS `ios` / `android` | `EXPO_PUBLIC_API_BASE` in `eas.json` |

Release builds bake `EXPO_PUBLIC_API_BASE` into the bundle at build time, so
end users never see or edit a server field. Development builds, or a build with
`EXPO_PUBLIC_ALLOW_API_OVERRIDE=1`, show the editable **Server** card in
Settings. Copy `.env.example` to `.env` only when you need a fixed local host.

For a locally built Android release:

```bash
scripts/android-build.sh --apk \
  --allow-cleartext \
  --api-base http://<your-lan-ip>:3006
```

Production builds must use HTTPS; Android blocks cleartext HTTP in release
builds.

## API contract

All paths below are relative to the configured API base. Requests carry
`X-Session-Id`, `X-Platform`, `X-App-Version` and `X-Training-Consent`.

| Method | Path | Used for |
| --- | --- | --- |
| `GET` | `/health` | Settings → Test |
| `POST` | `/api/classify?lang=<en\|zh\|ms\|ta>` | Photo + optional question |
| `GET` | `/api/history?limit=<1-200>` | History and Insights |
| `DELETE` | `/api/history/:file_id` | Delete one scan |
| `DELETE` | `/api/history` | Clear all server scans |
| `POST` | `/api/feedback` | Rating or correction for a `record_id` |
| `POST` | `/api/conversation` | Follow-up question/answer turns |

The server clamps `/api/history` to 200 items; the client uses the same limit.
Image URLs in responses are API-relative (`/uploads/...`) and are resolved
against the configured base.

## Run

```bash
npm start          # Expo dev server
npm run ios        # native iOS run (requires a compatible Xcode)
npm run android    # native Android run
npm run web        # Expo web preview
```

The API must be reachable from the device or emulator. Start it from the
repository root with `cargo run -p ecoright-api` or `./start-services.sh`.

## Verify and build

```bash
npm run typecheck
npm run export:ios       # bundle validation, no signing
npm run export:android   # bundle validation, no signing
```

Signed Android builds use `scripts/android-build.sh` at the repository root;
see [`docs/MOBILE.md`](../../docs/MOBILE.md) and
[`docs/ANDROID_RELEASE.md`](../../docs/ANDROID_RELEASE.md). iOS release builds
go through EAS (`eas.json`).

## Brand assets and existing native projects

From the repository root, regenerate the current hexagon/check brand with
`bash scripts/generate-icons.sh --mobile-only` (local `rsvg-convert` and
Python 3 required). Omit `--mobile-only` to also regenerate site/store assets.
The generator updates the four Expo asset PNGs and, **only when `android/`
already exists**, synchronizes its launcher and splash resources using Node.js
and the installed mobile dependencies. No dependency download or native build
is part of image generation.

To sync or verify an existing Android project without rebuilding anything:

```bash
node scripts/sync-mobile-branding.cjs
node scripts/sync-mobile-branding.cjs --check
```

Both commands skip absent `android/` directories without creating them.
The synchronizer reads the local PNG inputs and colours in `app.json`. Across
mdpi/hdpi/xhdpi/xxhdpi/xxxhdpi it writes square and round launcher images
(48/72/96/144/192 px), adaptive foregrounds (108/162/216/324/432 px), and
splash logos (288/432/576/864/1152 px). Launcher `.webp` names retain Expo's
PNG-encoded output format. Only the two brand background colours and the old
template's stretched splash-window reference are adjusted; signing, Manifest,
Gradle and other native customizations are left alone. Source fingerprints
**and actual output hashes** are checked before reusing rendered images, so a
prebuild overwrite cannot be hidden by the cache. `--check` does not write.

`scripts/android-build.sh` synchronizes after prebuild and also with
`--no-prebuild`; `npm run android` synchronizes existing native resources via
its `preandroid` hook. If no native project exists yet, Expo creates it as usual;
use the main build script or run the synchronizer after that initial prebuild
so the template splash is also replaced. The standalone sync/generation
commands never create native projects.
When using `npx expo run:android`, Android Studio, or Gradle directly, run the
sync command first (these paths bypass the npm/build-script hooks). Do not use
`expo prebuild --clean` merely to refresh icons: it discards native edits.

For iOS, `app.json` inherits the opaque RGB `assets/icon.png` from `expo.icon`;
the legacy `expo.splash` input points to transparent `assets/splash.png` on the
brand background. There is currently no native `ios/` project, and image
generation never creates one. **SDK 58 does not include a legacy splash
resource generator, and this project does not currently depend on or configure
`expo-splash-screen`.** The Android synchronizer explicitly covers that gap;
the legacy iOS splash configuration alone is not proof of a branded native
launch screen. Before an iOS release, separately integrate a compatible splash
plugin and verify its generated launch screen. No plugin dependency is added
by this image-only repair. Expo Go and already-installed apps do not acquire a
new launcher icon by reloading JavaScript; install a new native build when
device verification is authorized. Device launcher masks, splash appearance
and launcher caches still require a real-device check.

## Project structure

```
src/
├── App.tsx                  Navigation and providers
├── components/              Shared cards, controls and UI primitives
├── screens/                 Home, Result, History, HistoryDetail, Insights, Settings
├── services/api.ts          Backend client and API-base detection
├── services/storage.ts      Local history cache
├── state/AppProvider.tsx    Settings, session and theme state
├── i18n.ts                  Four-language dictionary and formatters
├── theme.ts                 Design tokens
└── types.ts                 API and app types
```

## Troubleshooting

- **Cannot reach the API** — for direct access, confirm backend port `3006`
  is reachable from the phone on the same network. For Pi/macOS Docker proxy
  access, use the nginx consumer origin (default `8086`) and test its `/health`.
  Do not use the native Python static server as an API endpoint.
- **Android release cannot connect over HTTP** — rebuild with
  `--allow-cleartext` for LAN testing, or point the build at an HTTPS endpoint.
- **History is stale** — pull to refresh; the list falls back to the local cache
  when the server is unreachable.
