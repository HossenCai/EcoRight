# EcoRight — Architecture

Architecture of the current public source

## 1. System overview

```
┌──────────────────┐   ┌──────────────────┐   ┌──────────────────┐
│  Web app         │   │  iOS / Android   │   │  Control Room    │
│  web/            │   │  Expo (RN)       │   │  web/admin/      │
│  consumer UI     │   │  mobile/         │   │  operations      │
└────────┬─────────┘   └────────┬─────────┘   └────────┬─────────┘
         │                      │                      │
         └──────────────┬───────┴──────────────────────┘
                        │ HTTP/JSON + multipart
                 ┌──────▼───────┐
                 │  Axum API    │  crates/ecoright-api
                 │  :3006       │
                 └──┬───┬───┬───┘
                    │   │   │
        ┌───────────┘   │   └──────────────┐
        ▼               ▼                  ▼
┌───────────────┐ ┌───────────────┐ ┌──────────────────┐
│ Rule engine   │ │ LLM client    │ │ Storage + Dataset │
│ rules/*.md    │ │ OpenAI/Claude │ │ uploads/, dataset/│
│ + rules.json  │ │ /Google/mock  │ │ append-only JSONL │
└───────────────┘ └───────────────┘ └──────────────────┘
```

## 2. Module boundaries

| Module | Path | Responsibility |
| --- | --- | --- |
| Consumer web app | `web/index.html`, `web/assets/` | Upload, classify, history, insights, settings. No admin features. |
| Admin console | `web/admin/` | Dataset browser/export, rules, system status, model pool. |
| Mobile app | `mobile/ecoright-mobile/` | Expo/React Native app, iOS-first with Android adaptation. |
| API | `crates/ecoright-api/` | HTTP endpoints, LLM orchestration, rules, storage, dataset. |
| Evaluation CLI | `crates/ecoright-eval/` | Standalone batch evaluation binary. |
| Rules | `rules/*.md` + `rules/guidance.md` + `settings/rules.json` | Rule data lives outside the code: markdown seeds the rule set, `guidance.md` holds prose for the prompt, and the writable JSON store is authoritative after the first admin save. Format: [`rules/README.md`](../rules/README.md). |
| Runtime data | `uploads/`, `dataset/` | User images and training records (never committed). |

The consumer app and the admin console have **separate serving ports**, styles
and JavaScript: consumer `/` is on `8086`, admin `/admin/` is on `3006` alongside
the API. With the native Python static server, consumer requests go directly to
backend port `3006`. With Docker nginx, they use the consumer page's own origin,
including when `WEB_PORT` is customized; nginx proxies only allowlisted consumer
API routes. Admin requests always use the admin page's own origin.
`web/admin/` remains the single admin source directory.

## 3. Request flow — classification

1. Client sends `POST /api/classify?lang=en` as `multipart/form-data`:
   - `image` — required
   - `text` — optional user question
   - `session_id`, `platform`, `app_version`, `consent` — optional context
   - Headers `X-Session-Id`, `X-Platform`, `X-Training-Consent`, `X-User-Id`
2. `handlers::classification` validates and stores the image through
   `StorageService` (`uploads/YYYY-MM/{file_id}.jpg` + sidecar JSON).
3. `PromptBuilder` renders the **live** rule set — `settings/rules.json` when it
   exists, otherwise the markdown files in `rules/` (plus `rules/guidance.md`) —
   plus any free-text operator `guidance`. Admin edits apply to the next request;
   no restart is needed. The crate ships no built-in waste policy: with no rule
   set loaded, the prompt says so and asks for a conservative answer.
4. `LlmClient` calls the configured provider (or `mock` for tests).
5. Results are:
   - returned to the client with `record_id` and `session_id`;
   - written as a `ClassificationRecord` to `dataset/records/YYYY-MM.jsonl`
     only when training-consent settings permit dataset storage;
   - written to the image sidecar for history replay.
6. Clients may attach feedback (`POST /api/feedback`) and conversation turns
   (`POST /api/conversation`).

Failed LLM calls are also recorded (`result.success = false`) when dataset
storage is permitted, so model failures can be analysed later. Uploads and
classification results are retained separately for operational history even
without training consent, until deleted. The category vocabulary and colour
mapping remain fixed in code; only item-specific rules and guidance are data.

## 4. Key design decisions

**File-backed JSONL, not a database.** Records are append-only and easy to
stream into a training pipeline without an export job. Writes are serialised by
a `tokio::sync::Mutex`; reads tolerate malformed trailing lines. This keeps the
deployment dependency-free and portable.

**Separate consumer and admin services.** Consumer static files on port `8086`
are limited to `index.html` and `assets/`; Docker nginx additionally proxies an
explicit consumer API allowlist. Admin UI/API paths return `404` without redirection.
Port `3006` serves APIs and `/admin/`; `/`, `/index.html` and `/assets`
paths return `404`. Neither port serves `uploads/` as a directory: consumers
use the session-scoped `/api/history/:file_id/image`, admins use
`/api/admin/images/:file_id`. User-facing pages never load admin JavaScript.
This reduces exposure, while `ADMIN_TOKEN` remains the authentication mechanism for
`/api/admin/*`. The static admin HTML/CSS/JS have no server-side authentication.
The former `/api/evaluate/*` HTTP surface has been removed; model evaluation now
runs through the `ecoright-eval` CLI, so there is no unauthenticated job runner
on the API port.

**Consent is first-class and opt-in.** Every record carries
`training_consent`. A scan is written to the training dataset only when the
client explicitly grants consent; without it the image is still classified and
kept for the uploader's own history, but no training record is created. Set
`ECORIGHT_STORE_UNCONSENTED=true` only for an internal dataset that never
serves real users. Deleting a scan removes the image, the dataset record,
linked conversation turns and feedback.

**Traffic is first-party and cookie-free.** The web app, marketing site and
mobile app post page views to `POST /api/events`; the API appends them to
`events/YYYY-MM.jsonl` and the admin console aggregates them. There is no
Google Analytics, no advertising SDK and no third-party script: the data stays
on the deployment, uses only the anonymous session identifier the API already
sees, and needs no consent banner. An optional `CF-IPCountry` header (set by
Cloudflare) supplies the country; the IP itself is never stored.

**Platform-aware clients.** Web, iOS and Android send `X-Platform` and
`X-App-Version`, so the dataset can be sliced by client for evaluation and
model tuning.

## 5. Storage layout

```
uploads/
  YYYY-MM/
    {file_id}.jpg          original image
    {file_id}.json         sidecar: upload metadata + classification record
  metadata.json            legacy aggregate (kept for compatibility)
dataset/
  records/YYYY-MM.jsonl    one ClassificationRecord per line
  conversations/YYYY-MM.jsonl
  feedback.jsonl
events/
  YYYY-MM.jsonl            page views and named events (first-party traffic)
```

## 6. API surface

| Area | Endpoints |
| --- | --- |
| Health | `GET /health`, `GET /privacy` |
| Classification | `POST /api/classify`, `POST /api/batch/classify`, `POST /api/upload` |
| History (session-scoped) | `GET /api/history`, `GET /api/history/:file_id`, `GET /api/history/:file_id/image`, `DELETE /api/history/:file_id`, `DELETE /api/history` |
| Rules | `GET /api/rules`, `GET /api/rules/all` |
| Rules (admin) | `GET/POST/PUT /api/admin/rules`, `PUT/DELETE /api/admin/rules/:id`, `/export`, `/import`, `/guidance`, `/reload` |
| Dataset (client) | `POST /api/feedback`, `POST /api/conversation`, `POST /api/events` |
| Traffic (admin) | `GET /api/admin/traffic` |
| Admin | `GET /api/admin/overview`, `/system`, `/dataset/stats`, `/dataset/records`, `/dataset/export`, `/images/:file_id`, `/conversations` |

See [API.md](API.md) for request/response details.

## 7. Deployment topology

- The Rust binary on `3006` serves APIs and `web/admin/` mounted at `/admin/`.
  It has no consumer static fallback and does not expose `uploads/` as a
  directory; admin images go through `/api/admin/images/:file_id`.
- `start-services.sh` launches the API on `3006` and `scripts/serve-web.py` on
  `8086`. The latter allows only consumer `index.html` and `assets/`, never
  `admin/`, and does not proxy APIs; the browser calls `3006` directly.
- Docker publishes the same default host ports: API `3006:3006`, nginx `8086:80`.
  The API also listens on `3006` internally; nginx's internal listener stays
  `80`. The backend image contains only `web/admin/`; nginx mounts only consumer
  `index.html` and `assets/`. No source duplication is needed, and unknown static
  paths return `404` instead of an SPA fallback. Docker consumer API calls use
  the page's own origin even when `WEB_PORT` changes.
- nginx no longer serves `uploads/`; images are proxied through
  `/api/history/:file_id/image` and scoped to the caller's session. nginx
  retains `/nginx-health` and proxies only the consumer API routes:
  classification/batch/upload, history (including the image endpoint), rules,
  feedback and conversation. `/api/admin` is rejected, and the removed
  `/api/evaluate` path is still rejected as defence in depth; there is no
  wildcard API proxy. Backend `/health`, `/privacy` and the optional monitoring
  services remain separate from public consumer routing.
- Keep backend port `3006` restricted to trusted operators or an authenticated
  reverse proxy. Docker consumers use their own origin through nginx, so TLS
  deployments keep HTTPS API calls on that consumer origin without exposing
  `3006`. If an independent API base is configured explicitly, it must be
  reachable over HTTPS. Admin UI and API must share the admin proxy's origin.
- Persist `uploads/` and `dataset/` beneath `ECORIGHT_DATA_DIR` and back them up
  together. Compose mounts these directories independently and persists runtime
  model-pool selection in the `ecoright-settings` volume at `/app/settings`.
