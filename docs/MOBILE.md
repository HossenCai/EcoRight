# EcoRight — Mobile

Current public source version: see `Cargo.toml` and `src/version.ts`.
Native artifacts must be rebuilt and verified independently.

The mobile client is an Expo (React Native) app in
`mobile/ecoright-mobile/`. It is designed **iOS-first**, with Android
adaptations applied where platform conventions differ.

## 1. Stack

| Piece | Version |
| --- | --- |
| Expo SDK | 58 |
| React Native | 0.88.1 |
| React | 19.3.0 |
| TypeScript | 5.9 (strict) |
| Navigation | React Navigation 7 (bottom tabs + native stack) |
| Storage | `@react-native-async-storage/async-storage` |
| Media | `expo-image-picker` |
| UI | `expo-blur`, `expo-linear-gradient`, `expo-haptics`, `@expo/vector-icons` |

## 2. Information architecture

```
Root stack
└── Tabs
    ├── Home        → pick/take photo, question, classify
    ├── History     → HistoryDetail
    ├── Insights
    └── Settings
Result screen (pushed from Home)
```

- **Home** — large display title, image card with camera/gallery actions,
  question field, primary CTA. The last result is reachable immediately.
- **Result** — hero image with gradient, summary strip (latency, confidence,
  item count), per-item cards with feedback/correction, follow-up question.
- **History** — grouped list, search, pull to refresh, cached offline fallback.
- **HistoryDetail** — full record replay, delete.
- **Insights** — totals, recyclable share, average confidence, category mix,
  top items, last 7 days.
- **Settings** — API base with health check, language, appearance, training
  consent, clear local/server data, version info.

### Languages

Four languages ship in the app: English, 简体中文, Bahasa Melayu and தமிழ்
(`Lang = 'en' | 'zh' | 'ms' | 'ta'`).

- `src/i18n.ts` holds a typed dictionary per language (`typeof en`), so a
  missing key is a compile error, plus `localizedField()` which reads
  `item_ms` / `item_ta` … and falls back to the English field.
- `src/theme.ts` carries the four category labels; `CategoryPill` picks
  `meta[settings.lang] || meta.en`.
- The Home header chip cycles the four languages; Settings has a 2×2
  `Segmented` grid.
- Result/history screens render the localized fields and use `dateLocale()`
  for dates.
- Long Tamil/Malay strings are why several rows wrap (`flexWrap`) instead of
  squeezing: header badges, item-card pills, section headers and the
  camera/library button row all drop to a second line rather than overflow.

## 3. iOS-first design decisions

- **Blurred tab bar** (`expo-blur`) over content, with a hairline separator.
- **Large display type** and generous spacing; content scrolls under the bar
  with bottom padding.
- **Haptics** on primary actions and feedback (`expo-haptics`).
- **Native stack transitions** and swipe-back; safe-area handling via
  `react-native-safe-area-context`.
- **System appearance** by default (`userInterfaceStyle: automatic`), with
  light/dark/system override in Settings.
- **Image picker** uses the native action sheet (camera / library).

## 4. Android adaptations

- Solid (non-blurred) tab bar and elevation-based shadows.
- Status bar and navigation bar colours follow the theme; edge-to-edge enabled.
- Android ripple/opacity feedback on pressables.
- Back button handled by React Navigation; no custom gesture assumptions.
- Permissions declared in `app.json`: `INTERNET` and `CAMERA`. The image picker
  uses the system photo picker on Android 13+, so broad media access is not
  needed; `READ_MEDIA_IMAGES` is explicitly blocked so a library cannot add it
  back. Google Play's photo/video permissions policy treats an unnecessary
  broad media permission as a review problem.
- The library path never asks for a permission on Android. `launchImageLibraryAsync`
  returns a read-granted URI from the system picker (or `ACTION_GET_CONTENT` on
  older releases), so `requestMediaLibraryPermissionsAsync` is iOS-only in
  `HomeScreen.tsx`. On Android 12 and below that request also covers
  `WRITE_EXTERNAL_STORAGE`; asking for it just to open the picker was
  unnecessary, and while the permission was blocked the request always came
  back denied, so the picker never opened.
- `WRITE_EXTERNAL_STORAGE` is not blocked because expo-image-picker's camera
  path requires it on Android 9 and below. It is declared with
  `maxSdkVersion=32`, so it does not exist on Android 13+.

## 5. Configuration

The API endpoint is **not a user-facing setting** in release builds. It is
baked into the bundle at build time from `EXPO_PUBLIC_API_BASE` (Expo inlines
`EXPO_PUBLIC_*` variables), and the editable field in Settings only appears in
development builds or when a build opts in with
`EXPO_PUBLIC_ALLOW_API_OVERRIDE=1`.

This mirrors the server side: the backend reads its own `.env`
(`LLM_BASE_URL`, `ADMIN_TOKEN`, …), while the app gets its endpoint from its
build environment — the two are separate artifacts and cannot share one file.

| Build | `EXPO_PUBLIC_API_BASE` | Settings → Server |
| --- | --- | --- |
| Expo Go / `npm start` | unset — derived from the Metro host | visible |
| EAS `preview` | LAN URL for device testing (`eas.json`) | hidden |
| EAS `production` | production URL (`eas.json`) | hidden |
| QA build needing an override | any URL + `EXPO_PUBLIC_ALLOW_API_OVERRIDE=1` | visible |

Set it three ways, in order of precedence:

1. `mobile/ecoright-mobile/.env` (git-ignored; copy `.env.example`) — for local
   runs against a fixed host;
2. `eas.json` → `build.<profile>.env` — for EAS builds (replace the
   `REPLACE_WITH_*` placeholders);
3. the EAS dashboard / `eas env:create` — when the URL should not live in git.

Development behaviour without the variable: the app reuses the Metro host (LAN
IP on a physical device, `localhost` in the simulator) with port `3006`.
Android emulators are detected automatically and use `http://10.0.2.2:3006`
instead of `localhost`. The field can also be set manually to
`http://localhost:3006` (iOS simulator) or `http://<your-lan-ip>:3006`
(physical device). It does not auto-select the consumer port `8086`. For a
Docker deployment, you may explicitly set the API base to its nginx consumer
entry point (`http://<your-lan-ip>:8086` by default, or a custom `WEB_PORT`),
which proxies consumer API routes without exposing the admin port. The native
Python static server does not offer this proxy; use backend port `3006` there.

`settings.apiBaseAuto` records whether the address is still derived (sparkle
icon) or was saved manually (lock icon); **Auto-detect** restores the derived
address. The screen has separate **Test** (calls `/health` without saving) and
**Save** buttons. Release builds ignore any stored override and always use the
build-time endpoint.

Every request sends:

```
X-Session-Id: <persisted session id>
X-Platform: ios | android
X-App-Version: 0.1.0
X-Training-Consent: true | false
```

### API contract

The client calls the backend API on port `3006` by default in development, or
uses the configured Docker nginx / deployed HTTPS consumer API entry point.
It never loads the consumer web UI and never calls `/admin` or `/api/admin/*`.

| Method | Path | Used for |
| --- | --- | --- |
| `GET` | `/health` | Settings → Test |
| `POST` | `/api/classify?lang=<en\|zh\|ms\|ta>` | Photo + optional question |
| `GET` | `/api/history?limit=<1-200>` | History and Insights |
| `DELETE` | `/api/history/:file_id` | Delete one scan |
| `DELETE` | `/api/history` | Clear all server scans |
| `POST` | `/api/feedback` | Rating or correction for a `record_id` |
| `POST` | `/api/conversation` | Follow-up turns |

`GET /api/history` clamps `limit` to 200 server-side; the client clamps it to
the same value before sending. Response image URLs are API-relative and are
resolved against the configured base.

Images are compressed by `expo-image-picker` (`quality: 0.8`) and uploaded
with `expo/fetch` + an `expo-file-system` `File` part — React Native 0.88's
`FormData` rejects the legacy `{ uri, name, type }` shape. Any picked file over
1.5 MB is re-encoded first (`expo-image-manipulator`, longest edge 1600 px,
JPEG quality 0.75), so a phone photo uploads in a few hundred KB. The API
accepts request bodies up to 25 MB and downscales further to
`LLM_MAX_IMAGE_EDGE` before calling the model.

## 6. Local development

```bash
cd mobile/ecoright-mobile
npm ci
npm run typecheck
npm start          # Expo dev server
npm run ios        # requires Xcode + iOS Simulator
npm run android    # requires Android Studio + emulator/device
```

The API must be reachable from the device/emulator. Start it with:

```bash
cd ../..
cargo run -p ecoright-api
```

> **Toolchain note:** React Native 0.88 requires Xcode 16.1+, and Expo Go 58
> requires iOS 16.4+. If the local simulator or toolchain is older, use EAS for
> native builds or test on a supported physical iOS device. The iOS bundle itself
> can be checked with `npm run export:ios`; that is not native validation.

## 7. Builds

See [BUILD.md](BUILD.md) for the shared wrapper and explicit iOS archive/EAS
commands, [ANDROID_RELEASE.md](ANDROID_RELEASE.md) for signing, and
[RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) for the release gate.

- `scripts/build-public.sh android --apk --api-base https://app.ecoright.net`
  builds a signed release APK; `--aab` builds a Play upload bundle.
- `scripts/build-public.sh ios-export` exports JavaScript/resources only, not
  an IPA. Run it from the repository root after `npm ci` in the mobile project.
- Native `android/` and `ios/` projects are generated/ignored. Regenerate from
  first-party configuration; never change versions by hand-editing Gradle.
- For v0.1.0 Android local `versionCode` is 5, or higher if any higher code was
  distributed. iOS retains EAS remote build numbering and `autoIncrement`.
- Before a cloud build, authenticate to your own Expo account and explicitly
  create/link its EAS project; no public source setting authorizes a cloud job.
- A signed ad-hoc IPA only supports devices registered in its provisioning
  profile; development profiles impose their own device/Developer Mode limits.
  A store-signed IPA is for the store workflow, not arbitrary iPhone installation.

No build/install success or package size is asserted by this document.

## 8. Data and privacy

- Training consent is **opt-in**. The first launch shows a consent prompt; the
  answer is stored and can be changed in Settings → Privacy & data. Declining
  still allows classification — it only stops the scan from being written to the
  training dataset.
- Photos are re-encoded to JPEG on the device before upload, which also strips
  EXIF metadata such as GPS coordinates.
- **Clear local data** removes the cached history.
- **Clear server data** calls `DELETE /api/history`, which deletes images,
  records, conversations and feedback for this session.
- The privacy policy is served at `GET /privacy` and linked from the consent
  prompt and Settings. `EXPO_PUBLIC_PRIVACY_URL` must be set to that public
  HTTPS URL in the release build.
- The app never stores the admin token and has no admin features.

## 9. Store-build configuration

- `app.config.js` adds the iOS ATS exception (`NSAllowsArbitraryLoads`) and the
  local-network usage description **only for non-production builds**. Store
  builds must reach the API over HTTPS and ship no ATS exception.
- `supportsTablet` is `false`; confirm device/screenshot requirements in the
  current App Store console.
- `ios.privacyManifests` declares collected data types and required-reason API
  usage; `NSPrivacyTracking` is `false`.
- Release builds must set `EXPO_PUBLIC_API_BASE` and `EXPO_PUBLIC_PRIVACY_URL`
  in `eas.json`; verify the production profile points to the intended deployed service.
- Android local code comes from `app.json`; EAS uses `appVersionSource: remote`
  and iOS `autoIncrement`. Do not reset the iOS remote counter.

## 10. Known limitations

- No offline classification; history is cached but classification needs the API.
- No push notifications, accounts or cloud sync.
- Native icon/splash appearance must be tested on the final installed build.
- iOS simulator runs require Xcode 16.1+ and an iOS 16.4+ runtime; use EAS
  for native builds or a supported physical iOS device.
