# EcoRight

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

AI waste classification for Singapore's 3-bin recycling system — web, iOS and
Android clients on a shared Rust API, with a complete training-data pipeline.

Version: v0.1.0

Status: [Project status](docs/PROJECT_STATUS.md) ·
Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md) ·
Release: [v0.1.0](docs/release/v0.1.0/README.md)

[Website](https://ecoright.net) · [GitHub](https://github.com/HossenCai/EcoRight)

> **A reference implementation, not a rulebook.** EcoRight tells you which bin
> an item belongs in and explains why. Local rules change, and a model can be
> wrong: check with your local council or waste authority when it matters. The
> item-specific rules are replaceable data; the category vocabulary and colour
> mapping remain fixed in code.

## Screenshots

<table>
<tr>
<td align="center" width="50%"><img src="docs/assets/screenshots/ecoright-mobile-result.jpg" alt="EcoRight mobile classification result" width="300"></td>
<td align="center" width="50%"><img src="docs/assets/screenshots/ecoright-web-result.jpg" alt="EcoRight web classification result" width="300"></td>
</tr>
</table>

## What's in the box

| Surface | Path | URL (dev) |
| --- | --- | --- |
| Consumer web app | `web/index.html`, `web/assets/` | http://localhost:8086/ |
| Marketing site (EN/中文/MS/TA) | `web/site/` | https://ecoright.net/ |
| Admin Control Room | `web/admin/` | http://localhost:3006/admin/ |
| API + uploads + admin UI | `crates/ecoright-api/` | http://localhost:3006 |
| iOS / Android app | `mobile/ecoright-mobile/` | Expo dev server |

The consumer app and the admin console are separate apps with separate CSS,
JavaScript and serving ports. Port `8086` serves the consumer HTML/assets, never
admin files;
`/admin`, `/admin/*`, `/api/admin` and `/api/admin/*` return `404` without a
redirect. Port `3006` serves APIs and the admin UI at `/admin/`;
consumer `/`, `/index.html` and `/assets` paths return `404` there.

The marketing site (`web/site/`) is served by a second nginx server block
selected by `Host` header (`ecoright.net`, `www.ecoright.net`). It is static
apart from `/privacy`, which proxies to the API, and `/download/`, which serves
versioned, verified mobile artifacts when enabled. New Android/iOS packages
are pending rebuilding and verification; use the Web app or build from source
until they are published. An IPA is not an unrestricted iPhone installer.

With the native Python static server, the consumer app on `8086` calls the
backend on `3006` directly; the static server does not proxy API requests.
With Docker nginx (including macOS), the consumer app uses its own origin by
default, even with a custom `WEB_PORT`; nginx proxies an explicit consumer API
allowlist to the backend. The admin app always calls its own origin;
consumer images are read through the session-scoped
`/api/history/:file_id/image`, never a public `/uploads/` directory. nginx never
proxies admin or evaluation operations. Port
separation reduces exposure; `ADMIN_TOKEN` authenticates `/api/admin/*`. Admin
HTML/CSS/JS are publicly readable on the backend port and have no server-side
login protection. Keep that port on a trusted network or behind access controls.

## Features

- **Photo classification** — camera/gallery upload, optional question, voice
  input, results in four languages (English / 中文 / Bahasa Melayu / தமிழ்)
  with bin colour, reason and instructions.
- **Feedback loop** — thumbs up/down and label corrections stored as separate
  events, never overwriting the model output.
- **History and insights** — searchable, session-scoped history, per-scan
  detail, category mix, top items and weekly trend. Other sessions' scans and
  images are never listed or readable; the admin console can browse and export
  the full dataset.
- **Traffic view** — first-party, cookie-free page views and events from the
  web app, marketing site and mobile app, with referrers, countries, devices
  and a classify-per-visit rate. No Google Analytics, no third-party script.
- **Admin console** — dataset browser/export, traffic, rule editing
  (add/edit/delete, JSON import/export, natural-language guidance) and system
  status on the backend port; `/api/admin/*` requires `ADMIN_TOKEN` by default.
- **Training-data persistence** — with explicit training consent, requests are
  stored as append-only records: image reference, question, prompt, raw response,
  parsed result, consent, platform and client metadata. Without consent, images
  and results still remain in the uploader's operational history until deleted.
- **Privacy controls** — consent per record; deleting a scan removes its image,
  record, conversation turns and feedback.

## Architecture

```
Web (consumer) ─┐
Admin console  ─┼──▶ Axum API ──▶ LLM provider
iOS / Android  ─┘        │
                         ├──▶ rules/*.md + settings/rules.json (editable, live)
                         └──▶ uploads/ + dataset/ (JSONL)
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full picture and
[docs/DATA_PIPELINE.md](docs/DATA_PIPELINE.md) for the record schema.

## Quick start

### Prerequisites

- Rust 1.88+ (`cargo`)
- Python 3 (static web server for the dev script)
- `lsof` (the launcher checks process ownership before stopping services)
- A local vision model or a cloud LLM API key; for offline testing, set `LLM_PROVIDER=mock` and `LLM_POOL_ENABLED=0`
- Node 22.13+ (22.x LTS) only if you work on the mobile app

### 1. Configure

```bash
cp .env.example .env
# edit .env: ADMIN_TOKEN and your single endpoint (LLM_PROVIDER / LLM_BASE_URL / LLM_MODEL / LLM_API_KEY)
# keep LLM_POOL_ENABLED=0 for a single endpoint or mock; enable the pool only after configuring its endpoints
```

**Existing deployments:** installers preserve an existing `.env`; new defaults
do not migrate saved ports. For repository-root or Pi Docker deployments, check
`WEB_PORT=8086` and `API_PORT=3006`, then recreate the containers
(`docker compose up -d --build` at the repository root, or
`./deploy/pi/deploy.sh` for Pi). For native runs, check `ECORIGHT_PORT=3006`
and restart with the consumer static server on `8086`. Update any Cloudflare
Tunnel origin ports to match. macOS already uses these host ports; retain any
deliberate custom mappings rather than overwriting them blindly.
If a saved client API address still points to a previous backend port, update
it manually to `3006` for native/direct access, or to the current consumer origin
for Docker proxy access. Saved custom addresses are not automatically rewritten.

Generate an admin token:

```bash
openssl rand -hex 24
```

### 2. Run everything

```bash
./start-services.sh          # API :3006 + web :8086
./start-services.sh status
./start-services.sh stop
```

Then open:

- consumer app — http://localhost:8086/
- admin console — http://localhost:3006/admin/
- health — http://localhost:3006/health

### 3. Or run manually

```bash
# Only source a .env you created and reviewed: it is executable shell input.
set -a
. ./.env
set +a
cargo run -p ecoright-api          # APIs + /admin/ on :3006
# in a second terminal, from the repository root:
python3 scripts/serve-web.py 8086 web
```

The dedicated static server serves only the consumer app on port `8086`, with
API requests sent directly to `http://localhost:3006` (or the same LAN host on
`3006` when opened from another device). It does not proxy APIs. The Rust
server exposes `web/admin/` at http://localhost:3006/admin/ and returns `404` for
consumer static paths. Do not replace the dedicated server with
`python3 -m http.server`: serving all of `web/` would expose the admin directory.

### Offline / no API key

```bash
LLM_POOL_ENABLED=0 LLM_PROVIDER=mock LLM_MODEL=mock ADMIN_TOKEN=dev-secret cargo run -p ecoright-api
```

The mock provider returns a deterministic classification, which is enough to
exercise upload, history, feedback and the admin console.

### Local model / OpenAI-compatible server

Point `LLM_BASE_URL` at any OpenAI-compatible endpoint (Ollama, vLLM,
llama.cpp, LM Studio, …). `LLM_API_KEY` may stay empty in that case:

```bash
LLM_POOL_ENABLED=0 LLM_PROVIDER=openai LLM_BASE_URL=http://192.168.1.100:8084/v1 \
LLM_MODEL=qwen3.8-flash-next-iq3_s cargo run -p ecoright-api
```

Photos are downscaled server-side to `LLM_MAX_IMAGE_EDGE` (default 768 px on
the long edge) before they are sent to the model, so small-context servers
(e.g. 65536 tokens) work and uploads stay fast. The model must support vision;
a text-only server answers `400 … started without the vision encoder`, which
the API reports instead of retrying. Reasoning models (Qwen3 family) should
also set `LLM_DISABLE_THINKING=true`, otherwise their thinking block eats the
`max_tokens` budget and the JSON answer is truncated. See
[`LLM_SETUP.md`](LLM_SETUP.md) for a full local-model recipe.

To exercise the whole pipeline without a model at all, run the bundled stub:

```bash
python3 scripts/mock-llm-server.py --port 8099   # --no-vision to test that error path
LLM_POOL_ENABLED=0 LLM_PROVIDER=openai LLM_BASE_URL=http://127.0.0.1:8099/v1 \
LLM_MODEL=stub-vision LLM_API_KEY=stub cargo run -p ecoright-api
```

It logs the image size and pixel dimensions it received, which is the quickest
way to confirm downscaling works.

## Deploy on macOS (including Monterey 12.7.6)

Use the dedicated [macOS deployment](deploy/macos/README.md) with a compatible,
running Docker Desktop installation. It builds a Linux API image for Intel or
Apple Silicon, generates a separate configuration and admin token, and keeps
runtime data under `deploy/macos/data/`:

```bash
./deploy/macos/install.sh
./deploy/macos/deploy.sh
```

The consumer app is at `http://localhost:8086/`; the admin console is at
`http://localhost:3006/admin/`, and the API uses port `3006`. Docker nginx
proxies consumer API calls on the page's own origin, including with a custom
`WEB_PORT`; it still listens on `80` internally (`8086:80` by default), while
the API also listens on `3006` internally (`3006:3006`).

The default model is `mock`; edit `deploy/macos/.env` for real classification.
Monterey needs a compatible historical Docker Desktop release: the latest
Desktop no longer supports it. The Raspberry Pi installer uses Linux-specific
commands and must not be run on macOS. See the guide for port conflicts, local
model access through `host.docker.internal`, backups and LAN access.

## Deploy on a small Ubuntu VPS (without Docker)

For Ubuntu Server 24.04 LTS (x86_64 / aarch64), use the [native VPS guide](deploy/vps/README.md).
It supports building on a 1-core / 1-GB host with one Cargo job (swap may be
needed), then running a release binary with systemd and host nginx:

```bash
sudo ./deploy/vps/install.sh
./deploy/vps/build-binary.sh          # ordinary user; Rust 1.88+ required
sudo ./deploy/vps/deploy.sh
```

The frontend and API default to loopback `8086` / `3006`. Configure HTTPS or an
SSH tunnel before access; do not expose the admin/API port publicly. Runtime
files, secret configuration and persistent data live outside the checkout, so
build caches can be cleaned after verification. The guide covers swap, remote
model configuration, updates, rollback, backups and safe cleanup.

For the separate multi-stage Docker option, use the [Docker VPS guide](deploy/vps_docker/README.md).
It builds the Rust API in a disposable builder stage, keeps the runtime image non-root and
small, and can optionally add nginx on `8086` or an outbound Cloudflare Tunnel. Docker
adds application isolation and resource controls, but does not hide running files or secrets
from the VPS provider, hypervisor, Docker daemon or host root. The Docker guide covers
loopback defaults, image rollback, encrypted off-host backups and the 1 GB memory limits.

## Mobile app

```bash
cd mobile/ecoright-mobile
npm ci
npm run typecheck
npm start
```

The endpoint is baked in at build time from `EXPO_PUBLIC_API_BASE`
(`eas.json` per profile, or `mobile/ecoright-mobile/.env`); in development it
defaults to the Metro host on port `3006`. Release builds hide the server field
from Settings — end users never see or edit it. See
[docs/MOBILE.md](docs/MOBILE.md#5-configuration).

Build profiles are in `eas.json`; replace the hosted project’s EAS `projectId`, owner and
bundle identifiers before building. See [docs/MOBILE.md](docs/MOBILE.md).

For a **signed** APK or Play Store AAB built locally (no EAS), generate the
keystore once with `scripts/android-init-keystore.sh`, then run
`scripts/android-build.sh --apk --api-base https://…` (or `--aab`). The whole
flow — keystore backup, Play App Signing, version bumping, submission — is in
[docs/ANDROID_RELEASE.md](docs/ANDROID_RELEASE.md).

> Native iOS builds require an Xcode and macOS version supported by Expo SDK 58
> and React Native 0.88. JavaScript bundle export can also be validated on Linux.

## Project layout

```
crates/
  ecoright-api/        Axum API, rules, LLM client, storage, dataset
  ecoright-eval/       Batch evaluation binary
web/
  index.html           Consumer app
  assets/              Consumer CSS + JS
  admin/               Admin Control Room (separate app)
mobile/ecoright-mobile Expo app (iOS-first, Android adapted)
rules/                 Markdown rule seeds (admin edits persist to settings/rules.json)
docs/                  Architecture, API, data pipeline, web, mobile, deploy
docs/en/               English entry points: self-hosting, API, index
scripts/               Build, release, smoke-test and mock-LLM helpers
uploads/               Runtime images (gitignored)
dataset/               Runtime JSONL records (gitignored)
```

## Testing

```bash
cargo test --workspace
node --check web/assets/app.js
node --check web/admin/admin.js
(cd mobile/ecoright-mobile && npx tsc --noEmit)
./scripts/smoke-test.sh http://localhost:3006
```

The smoke test expects the API to be running and `ADMIN_TOKEN` to be exported
(or passed as the second argument). Run it against
`python3 scripts/mock-llm-server.py` when you have no model configured.

## Documentation

**Start here (English):** [docs/en/](docs/en/README.md) — self-hosting,
API reference, architecture, rule format.

- [Architecture](docs/ARCHITECTURE.md)
- [Self-hosting guide](docs/en/SELF_HOSTING.md)
- [API reference (EN)](docs/en/API.md) · [API reference (中文)](docs/API.md)
- [Rule format](rules/README.md)
- [Data pipeline](docs/DATA_PIPELINE.md)
- [Web apps](docs/WEB.md)
- [Mobile app](docs/MOBILE.md)
- [Android release build](docs/ANDROID_RELEASE.md)
- [Deployment](docs/DEPLOY.md)
- [Raspberry Pi 400 deployment](deploy/pi/README.md)
- [macOS deployment (including Monterey 12.7.6)](deploy/macos/README.md)
- [Ubuntu VPS native deployment (1 core / 1 GB)](deploy/vps/README.md)
- [Ubuntu VPS Docker deployment (multi-stage, optional Tunnel)](deploy/vps_docker/README.md)
- [Project status](docs/PROJECT_STATUS.md)
- [Roadmap](docs/ROADMAP.md)
- [Store release checklist](docs/STORE_RELEASE.md)
- [First public source release v0.1.0](docs/release/v0.1.0/README.md)
- [Build guide](docs/BUILD.md)
- [Automated release workflow](docs/RELEASE_WORKFLOW.md)
- [Release checklist](docs/RELEASE_CHECKLIST.md)
- [VPS upgrade](docs/release/v0.1.0/VPS_UPGRADE.md)
- [Evaluation](docs/EVALUATION.md) (offline CLI)

## Public source releases

Build from the audited source release, or follow [the source release procedure](docs/OPEN_SOURCE_RELEASE.md)
to export a clean committed snapshot and initialize a new public repository.
The public starting point is v0.1.0; signed Android and iOS packages must be rebuilt
and verified separately before GitHub Release and website downloads are enabled.

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the development setup, the checks
CI runs, and the DCO sign-off requirement. Security issues go to
[`SECURITY.md`](SECURITY.md), not a public issue. The name and logo are covered
by [`TRADEMARKS.md`](TRADEMARKS.md).

## Configuration

All settings are environment variables; see [`.env.example`](.env.example).
The most important:

| Variable | Purpose |
| --- | --- |
| `LLM_PROVIDER` / `LLM_MODEL` / `LLM_API_KEY` | Model provider (`openai` for OpenAI-compatible endpoints, or `mock`). |
| `LLM_BASE_URL` | OpenAI-compatible endpoint for self-hosted models (key optional). |
| `LLM_MAX_IMAGE_EDGE` | Long-edge px for server-side downscaling before upload to the model (default 768, `0` disables). |
| `LLM_DISABLE_THINKING` | Send `chat_template_kwargs.enable_thinking=false` for Qwen3-style reasoning models (default off). |
| `ECORIGHT_PORT` / `ECORIGHT_BIND` | API listen port and address (default `3006`, `127.0.0.1`). |
| `ECORIGHT_DATA_DIR` | Root for `uploads/` and `dataset/`. |
| `ADMIN_TOKEN` | Protects `/api/admin/*`; required for startup. |
| `ECORIGHT_INSECURE_LOCAL_ADMIN` | Explicitly disable admin authentication for local development; requires a loopback bind address. |
| `ECORIGHT_STORE_UNCONSENTED` | Keep records without training consent (default `false`; internal datasets only). |
| `ECORIGHT_DEFAULT_CONSENT` | Consent assumed when the client is silent (default `false`; opt-in). |
| `ECORIGHT_STORE_PROMPT` / `ECORIGHT_STORE_RAW_RESPONSE` | Store full LLM traces. |

## Data and privacy

- Runtime data lives in `uploads/` and `dataset/` and is never committed.
- Training records are opt-in by default and carry `training_consent`; training
  exports must use `consent_only=true`. Refusing training does not disable upload
  or classification-history storage; delete scans to remove that operational data.
- Deleting a scan cascades to its record, conversation turns and feedback.
- Back up `uploads/` and `dataset/` together — records without images are not
  usable for training.

## License

**Code** — Rust, TypeScript, and the HTML/CSS/JavaScript of the applications — is
licensed under **MIT OR Apache-2.0**, at your option. See
[`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE).

**Content** — the rule set in `rules/`, documentation, store copy, site text and
artwork — is licensed under **CC BY 4.0**. See
[`LICENSE-CONTENT`](LICENSE-CONTENT). Brand and trademark use is separately
covered by [`TRADEMARKS.md`](TRADEMARKS.md); third-party components and assets
retain their own terms, listed in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
The Web ZIP carries all five license/notice files at its root; project-built
Docker runtime images carry them at `/usr/share/licenses/ecoright/`.

The waste classification rules are **data, not code**: a deployment supplies its
own `rules/` directory for item-specific rules and local guidance. Category
enums and category-to-colour mapping are fixed in code, so this is not an
arbitrary taxonomy or bin-colour engine. See [`rules/README.md`](rules/README.md) for the format and how
to replace the rule set.
