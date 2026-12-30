# EcoRight — Web

Last updated: 2026-12-10

The web surface is split into two independent apps:

| App | URL | Audience | Files |
| --- | --- | --- | --- |
| Consumer app | `http://localhost:8086/` | People scanning waste | `web/index.html`, `web/assets/app.css`, `web/assets/app.js` |
| Control Room | `http://localhost:3006/admin/` | Operators / maintainers | `web/admin/index.html`, `web/admin/admin.css`, `web/admin/admin.js` |

They share no CSS or JavaScript. Both are plain HTML/CSS/JS — no build step, no
framework, no npm install. Keep `web/admin/` as the single admin source directory;
serving it separately does not require moving or duplicating it.

The consumer static surface on port `8086` is limited to `web/index.html` and
`web/assets/`. `/admin`, `/admin/*`,
`/api/admin` and `/api/admin/*` return `404`, with no redirect to the backend.
Port `3006` serves APIs and only the admin UI at `/admin/`; consumer
`/`, `/index.html`, `/assets` and `/assets/*` return `404`. Uploaded images are
not served as a directory on either port: consumers use the session-scoped
history image endpoint and the admin console uses
`/api/admin/images/:file_id` with its token. Docker nginx retains consumer API
compatibility via an explicit allowlist and proxies history images through the
session-scoped `/api/history/:file_id/image`. Admin operations are never proxied
through `8086`.

### Hosting modes and the marketing site

Python static hosting (`./start-services.sh`) and Docker nginx are alternative
ways to serve the **same consumer app**, not separate frontend products. Both
use host port `8086`; Python sends API calls directly to `3006`, while nginx
proxies allowlisted consumer API calls on the page's own origin.

In Docker, the marketing site (`web/site/`) shares nginx and host port `8086`
with the consumer app. Routing uses the request's `Host`: `ecoright.net` and
`www.ecoright.net` serve the marketing site; `app.ecoright.net` and the default
`localhost` entry serve the consumer app. No extra frontend port is required.
The Python static server serves only the consumer app, without this marketing
host routing. The admin console remains on backend port `3006` at `/admin/`.

## 1. Consumer app

### Screens

- **Home** — hero, camera/gallery drop zone, optional question, voice input,
  classification results, feedback and correction controls.
- **History** — searchable list of past scans, detail modal, per-item and
  clear-all delete.
- **Insights** — scan totals, recyclable share, average confidence, category
  mix, top items, last 7 days.
- **Settings** — language (EN / 中文 / BM / தமிழ்), theme (system/light/dark), training
  consent, API base URL, clear local/server data.

### Behaviour

- **Compression** — images are resized and re-encoded in the browser before
  upload (max edge ~1600 px, JPEG quality ~0.85) to keep requests small.
- **Session** — a separate random `session_id` is generated per browser and
  normalized API base (origin plus path, without trailing slashes, query or hash).
  Switching A → B → A restores each service's own ID rather than exposing A's
  credential to B. Legacy IDs are bound to the current service once. Switching
  clears visible scan/detail state and rejects old asynchronous responses; it
  preserves the training-consent choice.
- **Consent** — the settings switch is sent as `X-Training-Consent`; the choice
  is stored in `localStorage`.
- **Voice** — the Web Speech API is used when available; the transcript is sent
  as part of the question and stored in `user_input.voice_transcript` when the
  backend can attribute it.
- **Feedback** — thumbs up/down and a correction form post to `/api/feedback`
  with the returned `record_id`.
- **Follow-up questions** — reuse the stored image, call `/api/classify` again,
  and log the turn via `/api/conversation`.
- **Offline-ish history** — successful history is cached by API base and session
  (`ecoright_history_cache_v3:<encoded-api-base>:<session>`). Mobile history uses
  the same two-part isolation. Old caches without a trustworthy API identity are
  discarded instead of being migrated to an arbitrary service.

### Design system

`web/assets/app.css` defines tokens on `:root` and overrides them for dark mode:

- colours: `--bg`, `--surface`, `--ink`, `--muted`, `--brand`, `--accent`,
  category colours (`--recycle`, `--general`, `--special`, `--garden`);
- radii, shadows, spacing, type scale;
- components: hero, upload dropzone, result cards, history rows, insight bars,
  bottom navigation, sheets, toasts, empty states.

The layout is mobile-first with a bottom navigation bar; at ≥ 900 px it becomes
a centred column with a sticky header. All interactive controls are keyboard
reachable and labelled.

## 2. Control Room (`/admin/`)

A separate dark console with its own visual language.

### Sections

| Section | What it does |
| --- | --- |
| Overview | KPI tiles (records, consented, failures, images, conversations, feedback), category/platform/language breakdown, recent records. |
| Traffic | Page views, distinct visitors, classifications and classify-per-view for the last 7/30/90 days, plus referrers, countries, devices, platforms, languages, top pages and named events. Data comes from `POST /api/events`; no third-party analytics. |
| Dataset | Filter by platform / consent / date, page through records, inspect a record, delete a record, export JSONL or JSON. |
| Rules | Add, edit and delete rules; import/export the full JSON document; maintain free-text guidance appended to the classification prompt. |
| System | Version, uptime, LLM provider/model, runtime model-pool selection, rules count, data dir, schema version, admin auth state. |

Rule edits are persisted to `ECORIGHT_DATA_DIR/settings/rules.json` and rendered
into the prompt on the next classification, so no restart is needed. The bundled
`rules/*.md` files only seed the first start; once the JSON store exists it is
authoritative. "Additional guidance" accepts natural-language text and overrides
the structured rules when they conflict.

### Authentication

- Set `ADMIN_TOKEN` in the environment; startup rejects an empty token.
  Explicit `ECORIGHT_INSECURE_LOCAL_ADMIN=true` is available only on loopback.
- The console asks for the token once and stores it in `sessionStorage`.
- Requests send `X-Admin-Token: <token>`; a `401` clears the token and returns
  to the login gate.
- `ADMIN_TOKEN` is enforced by `/api/admin/*`, not by the static HTML server.
  The admin HTML/CSS/JS are readable on port `3006` without a token. The browser
  login gate is a UI convenience; port separation reduces accidental exposure
  but does not replace API authentication or network access controls.
- The former `/api/evaluate/*` routes and the Evaluation console tab have been
  removed. Model evaluation now runs offline through the `ecoright-eval` CLI,
  so the backend no longer exposes an unauthenticated job runner.

```bash
# generate a token
openssl rand -hex 24
```

### Running

Start both services from the repository root:

```bash
./start-services.sh
# consumer:  http://localhost:8086/
# admin:     http://localhost:3006/admin/
# API:       http://localhost:3006
```

Or run them in separate terminals:

```bash
cargo run -p ecoright-api
python3 scripts/serve-web.py 8086 web
```

Use the dedicated consumer static server. A generic `python3 -m http.server`
rooted at `web/` also serves its admin subdirectory and violates the separation.
Running only Rust exposes the admin UI and API, with no consumer static fallback.
The launcher finds Cargo in `PATH` or `${CARGO_HOME:-$HOME/.cargo}/bin` and builds
the selected Rust profile incrementally before stopping services for a restart.
A missing toolchain or failed build leaves existing services running. Restart preserves
custom ports and stops only listeners whose working directory and command match this
project; `lsof` is required for those process checks.

With the native Python static server, the consumer page on `8086` defaults to
the same host's API on `3006`; Python does not proxy API requests. With Docker
nginx (including macOS), HTTP and HTTPS pages default to the current consumer
origin, including when `WEB_PORT` is customized. nginx forwards only allowlisted
consumer API routes to the API container on `3006`; its own internal listener
remains `80` (default host mapping `8086:80`, API mapping `3006:3006`). Saved
custom API settings override these defaults and are not automatically rewritten.
After a move, manually update a stale direct backend address to `3006`, or use
the current consumer origin for Docker proxy access; preserve deliberate custom
API endpoints.
The admin console uses `window.location.origin` for API calls, so an
admin reverse proxy must keep `/admin/` and the backend API on the same origin.
Docker nginx on port `8086` rejects admin and evaluation paths with `404`; it
does not redirect operators or provide an alternative admin origin. HTML and
unversioned JS/CSS revalidate on navigation to pick up deployments.

## 3. Development notes

- No bundler: edit the files and refresh.
- `node --check web/assets/app.js` and `node --check web/admin/admin.js` catch
  syntax errors.
- Keep the two apps separate: admin features must not be added to
  `web/index.html`, and consumer styling must not leak into `web/admin/`.
- Translations live in the `I18N` object in `app.js`, one dictionary per
  language (`en`, `zh`, `ms`, `ta`) — all four must keep the same keys. The
  header switch and the settings sheet both drive `state.lang`;
  `applyLanguage()` also sets `<html lang>` and re-renders `data-i18n` nodes.
- Model results carry `item_zh/_ms/_ta` (and the same for `category`,
  `reason`, `instructions`); `localizedField()` picks the active language and
  falls back to English when a translation is missing.
