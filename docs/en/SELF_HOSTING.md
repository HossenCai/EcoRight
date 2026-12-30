# Self-hosting EcoRight

Self-hosting the current public source

This guide takes you from a clean machine to a working deployment. It covers
the Docker path (recommended) and the plain `cargo` path.

> **You are the operator.** A self-hosted instance is your own service: you
> choose the model, you hold the data, and you are the data controller for your
> users. The privacy policy shipped at `/privacy` describes the maintainer's
> hosted instance at `app.ecoright.net`; write your own before serving the
> public.

## 1. What you need

| Component | Minimum | Notes |
| --- | --- | --- |
| OS | Linux or macOS | Windows works through WSL2 |
| Rust | 1.88+ | Only for the non-Docker path |
| Docker + Compose | any recent version | Recommended |
| Model endpoint | an OpenAI-compatible API | Hosted (OpenAI, NVIDIA NIM, OpenRouter, …) or local (Ollama, vLLM, llama.cpp) |
| Disk | ~2 GB + images | Each scan keeps its upload; the dataset is append-only |

No model key is needed for a local server. A vision-capable model is required:
the API sends the image as an OpenAI-style `image_url` content part.

## 2. Configure

```bash
cp .env.example .env
```

The minimum to get a first classification:

```ini
LLM_POOL_ENABLED=0                              # single endpoint; also required for mock
LLM_PROVIDER=openai
LLM_BASE_URL=https://your-endpoint.example/v1   # or http://localhost:11434/v1
LLM_MODEL=your-vision-model
LLM_API_KEY=                                    # empty for local servers
ADMIN_TOKEN=                                    # paste a generated token here
```

**Upgrading an existing deployment:** installers do not overwrite an existing
`.env`. Check `WEB_PORT=8086` and `API_PORT=3006` for repository-root / Pi
Docker deployments, then recreate containers with `docker compose up -d --build`
at the root or `./deploy/pi/deploy.sh` for Pi; `docker compose restart` alone
will not apply changed environment variables or port mappings. For native
runs, check `ECORIGHT_PORT=3006` and restart the static server on `8086`.
Update Cloudflare Tunnel origin ports too. macOS host defaults already use this
pair, so do not reset correctly configured or deliberately customized ports.

Generate the token with `openssl rand -hex 24` and paste the output into `.env`.
Startup rejects an empty token. Only local development may opt out with
`ECORIGHT_INSECURE_LOCAL_ADMIN=true`, and only on a loopback listener.

Useful switches:

| Variable | Default | Effect |
| --- | --- | --- |
| `ECORIGHT_DATA_DIR` | `.` | Where `uploads/`, `dataset/`, `events/`, `settings/` live |
| `ECORIGHT_PORT` | `3006` | API and admin console |
| `ECORIGHT_BIND` | `127.0.0.1` | Bind address |
| `LLM_MAX_IMAGE_EDGE` | `768` | Downscale before sending; `0` sends the original |
| `LLM_TIMEOUT` | `60` | Seconds per model call |
| `LLM_MAX_RETRIES` | `3` | Retries inside one endpoint (the pool sets this to 0) |
| `LLM_DISABLE_THINKING` | `false` | Skip reasoning blocks on hybrid models |
| `ECORIGHT_STORE_UNCONSENTED` | `false` | **Leave false**: only consented scans enter the training dataset |
| `ECORIGHT_DEFAULT_CONSENT` | `false` | **Leave false**: consent is opt-in |
| `LLM_POOL_ENABLED` | `0` | Spread requests over several endpoints |

See `.env.example` for the full list, including the optional LLM pool
(`LLM_EP_<n>_*`).

### The LLM pool

With several endpoints, one dead provider no longer fails a user request:

```ini
LLM_POOL_ENABLED=1
LLM_STRATEGY=least_latency        # or weighted, round_robin
LLM_POOL_BUDGET=75                # seconds one request may spend failing over
LLM_POOL_FAILURE_THRESHOLD=2      # consecutive failures before cooling down
LLM_POOL_COOLDOWN=90              # seconds out of rotation

LLM_EP_1_BASE_URL=https://integrate.api.nvidia.com/v1
LLM_EP_1_MODEL=your-model
LLM_EP_1_KEY_ENV=NIM_KEY_1        # name of the variable holding the key
LLM_EP_1_WEIGHT=1
LLM_EP_1_TIMEOUT=45

LLM_EP_2_BASE_URL=http://192.168.1.50:8888/v1
LLM_EP_2_MODEL=your-local-model
LLM_EP_2_WEIGHT=1
LLM_EP_2_TIMEOUT=12
```

Numbering stops at the first gap. `KEY_ENV` holds a variable *name*, so the key
never sits next to the endpoint definition. The admin console can pin a subset
at runtime; the choice survives restarts in `settings/llm-pool.json`.

## 3. Run it

### Docker

**macOS, including Monterey 12.7.6:** use the dedicated
[macOS guide](../../deploy/macos/README.md) and `deploy/macos/install.sh` followed
by `deploy/macos/deploy.sh`. It covers compatible Docker Desktop versions,
Intel/Apple Silicon builds, Mac file ownership, host model access and backups.
The latest Docker Desktop does not support Monterey. Do not run the Raspberry
Pi Linux installer on a Mac. That deployment has its own `.env` and `data/`,
and starts with the mock model for an offline demo. Its default host ports are
`8086` for the consumer app and `3006` for the API/admin console.

For the repository-root Docker setup:

```bash
docker compose up -d --build
curl -fsS http://localhost:3006/health     # -> OK
```

| Service | URL | Notes |
| --- | --- | --- |
| API + admin console | http://localhost:3006 | Admin at `/admin/` |
| Consumer web | http://localhost:8086 | nginx; blocks admin paths |
| Marketing site | `curl -H "Host: ecoright.net" http://localhost:8086/` | Second server block keyed on Host |

The API listens on `3006` inside the container and on the host by default
(`3006:3006`). nginx still listens on `80` inside the container (`8086:80` by
default). The Docker consumer app calls the API through its own origin and the
nginx consumer API allowlist, including with a custom `WEB_PORT`; do not append
the API port. Clear any previously saved custom API base if it points elsewhere.

The compose file mounts `uploads/`, `dataset/`, `rules/` and a named volume for
`settings/`. `rules/` is mounted read-only; admin edits are written to
`settings/rules.json` inside the volume.

### Without Docker

The executable does **not** auto-load `.env`. Prefer the launcher, which
loads it and starts both the API and the consumer static server. Only use a
`.env` you created and reviewed: the launcher sources it as shell input.
Keep `LLM_POOL_ENABLED=0` for a single endpoint or `LLM_PROVIDER=mock`.

```bash
./start-services.sh start 127.0.0.1 8086
./start-services.sh status
./start-services.sh stop
```

The native consumer app is at `http://localhost:8086/` and calls
`http://localhost:3006` directly (the same LAN host on `3006` for remote browser
access). The Python static server does not proxy API requests; this differs
from Docker nginx's same-origin mode. The admin console remains at
`http://localhost:3006/admin/`. Both services must be reachable from the browser
for native LAN testing; restrict the backend to trusted devices.

## 4. Replace the rules

Item-specific rules and guidance are data you can replace. The category
vocabulary (`Recyclable`, `Non-recyclable`, `Garden waste`, `Special waste`,
plus `Unknown`) and the category-to-colour mapping are fixed in code. Changing
Markdown does not introduce new categories or change those colours.

1. Read [`rules/README.md`](../../rules/README.md) for the markdown format.
2. Put your `*.md` files in `rules/`, plus `rules/guidance.md` for free-text
   operator guidance (it wins over the rules when they conflict).
3. Restart the API. Files are also watched, so an edit applies to the next
   classification.

**Precedence:** once an operator saves anything in the admin console, the
server snapshots the whole document to `settings/rules.json`, and **that file
wins over the markdown**. To go back to the files:

```bash
docker compose exec ecoright-api sh -c 'mv /app/settings/rules.json /app/settings/rules.json.bak'
docker compose restart ecoright-api
```

With no rule set at all, the prompt asks the model to be conservative and defer
to local guidance — it never invents a policy.

## 5. Put it behind a reverse proxy

Classification endpoints have no built-in rate limiting or TLS; event ingestion has a separate per-sender limit. Terminate TLS and add
limits at the edge. A minimal nginx config:

```nginx
server {
  listen 443 ssl http2;
  server_name waste.example.com;

  client_max_body_size 12m;

  location / {
    proxy_pass http://127.0.0.1:3006;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_read_timeout 120s;
  }

  # Never expose the admin API publicly.
  location /api/admin/ { deny all; }
  location /admin/     { deny all; }
}
```

If you expose the admin console, put it behind an identity-aware proxy
(Cloudflare Access, Tailscale, basic auth) in addition to `ADMIN_TOKEN`.
The admin HTML/CSS/JS are public files; only `/api/admin/*` is authenticated.

## 6. Data, backup and deletion

| Path | Contents |
| --- | --- |
| `uploads/YYYY-MM/<file_id>.jpg` | Scan images + JSON sidecars |
| `dataset/records/YYYY-MM.jsonl` | Append-only training records |
| `dataset/conversations/` | Follow-up turns |
| `dataset/feedback/` | Ratings and corrections |
| `events/YYYY-MM.jsonl` | Anonymous traffic events |
| `settings/rules.json` | Rule document after the first admin save |
| `settings/llm-pool.json` | Pinned endpoint selection |

Back up `uploads/`, `dataset/`, `events/` and `settings/` together; a record
without its image is not usable. Deleting a scan removes its upload, metadata
and linked dataset records/feedback/conversation turns, not aggregate traffic
events or operator settings. Runtime data is excluded from Git and Docker build contexts. Before preparing
a public source release, run `python3 scripts/check-public-source.py`; it checks
tracked paths and recognized credential formats without printing secret values.

Training consent controls dataset use, not operational storage: even without
consent, uploads and classification results remain in session-scoped history
until deleted. Deleting a scan from the app removes the image, the dataset record, its
conversation turns and its feedback. That is a promise the UI makes to users;
do not break it with a custom pipeline that copies records elsewhere.

## 7. Upgrade

For the VPS Docker path, follow the [v0.1.0 upgrade guide](../release/v0.1.0/VPS_UPGRADE.md)
to preserve configuration, runtime data, downloads and rollback images. The example
below applies only to the repository-root Compose stack after backup.

```bash
git fetch --tags
git checkout v0.1.0
docker compose up -d --build
```

Check `GET /api/admin/system` afterwards: `version` should match the tag, and
the rule count should be what you expect. Read `docs/API.md` for breaking
changes before crossing a minor version.

## 8. Secrets

Never commit, and never paste into an issue:

- `.env` (keys, `ADMIN_TOKEN`),
- `.credentials/` (Android keystore),
- `settings/`, `uploads/`, `dataset/`, `events/`,
- Cloudflare tunnel credentials.

The repository's `.gitignore` covers all of them. If you fork and add CI, keep
them in your CI secret store.

## 9. Troubleshooting

| Symptom | Check |
| --- | --- |
| `503 LLM_ERROR` | `LLM_BASE_URL`, key, model name; try the endpoint with `curl` |
| `400 MISSING_IMAGE` | multipart field must be named `image` |
| `413` | file over 10 MB; `client_max_body_size` on the proxy |
| Empty history | client is not sending `X-Session-Id` |
| Admin returns 401 | `ADMIN_TOKEN` mismatch; send `X-Admin-Token` |
| Rules ignored after editing markdown | `settings/rules.json` exists and wins — see §4 |
| Slow first scan | model cold start; set a short `LLM_EP_n_TIMEOUT` and use the pool |
