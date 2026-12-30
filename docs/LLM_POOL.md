# LLM Pool and Provider Evaluation

As of **2026-10-31**.

The API talks to one model through the `LlmClient` trait. A *pool* is a second
implementation of that trait that spreads each request over several
OpenAI-compatible endpoints. Handlers, prompts, rules and the dataset record are
unaware of it.

This document covers how to configure the pool and which models are actually
worth putting in it, measured against this project's own prompt and photos.

## 1. Why a pool

A single model is a single point of failure:

- a self-hosted server goes offline or loses its vision encoder;
- a free hosted tier rate limits one key;
- a reasoning model occasionally spends two minutes thinking.

The pool turns each of those into a failed *attempt* instead of a failed
*request*.

## 2. Configuration

The pool is off unless `LLM_POOL_ENABLED=1`. Everything else (max tokens,
temperature, thinking, image edge) is inherited from the single-endpoint
configuration.

| Variable | Default | Meaning |
| --- | --- | --- |
| `LLM_POOL_ENABLED` | off | Turns the pool on. |
| `LLM_STRATEGY` | `weighted` | `least_latency`, `weighted` or `round_robin`. |
| `LLM_POOL_BUDGET` | 75 | Seconds one request may spend failing over. |
| `LLM_POOL_FAILURE_THRESHOLD` | 3 | Consecutive failures before an endpoint cools down. |
| `LLM_POOL_COOLDOWN` | 60 | Seconds a failed endpoint stays out of rotation. |
| `LLM_EP_<n>_BASE_URL` | — | Endpoint root, e.g. `https://integrate.api.nvidia.com/v1`. |
| `LLM_EP_<n>_MODEL` | — | Model name as that provider spells it. |
| `LLM_EP_<n>_KEY_ENV` | — | Name of the variable holding the key; never a literal key. Empty only for an intentionally keyless endpoint. |
| `LLM_EP_<n>_WEIGHT` | 1 | Relative share under `weighted`. |
| `LLM_EP_<n>_TIMEOUT` | `LLM_TIMEOUT` | Per-endpoint request timeout in seconds. |

Numbering starts at 1 and stops at the first missing `BASE_URL`.

`KEY_ENV` holds a *variable name* so the key never sits next to the endpoint
definition:

```bash
LLM_EP_4_KEY_ENV=OLLAMA_KEY_1
OLLAMA_KEY_1=...
```

Literal keys in `KEY_ENV` are no longer supported. A referenced variable must be
set and nonempty; otherwise startup fails before any model receives an image.
Move existing inline keys into private environment variables before upgrading.

The root template also leaves the pool **off**. Enabling it is an explicit
choice to send images and questions to **every configured endpoint**, including
latency exploration and failover. A local model answering successfully does not
make the other endpoints local-only. Remove unwanted cloud blocks and renumber
the remaining blocks without gaps. Invalid but nonempty keys can still cause a
request to upload its body before the provider rejects authentication.

### Strategies

- **`least_latency`** — always the endpoint that answered fastest last time. An
  endpoint that has never answered reports 0 ms, so every endpoint gets one
  attempt before the pool settles. Best default: it follows whichever provider
  is quick today.
- **`weighted`** — smooth weighted round-robin (nginx's algorithm). Use it to
  pin a fixed share to a cheap or self-hosted endpoint.
- **`round_robin`** — equal turns; weights ignored.

### Failure handling

Each endpoint tracks consecutive failures and an "open until" timestamp. After
`LLM_POOL_FAILURE_THRESHOLD` failures in a row it is skipped for
`LLM_POOL_COOLDOWN` seconds. Cooling endpoints are still tried after every
healthy one, so a fully cooling pool degrades to the old behaviour rather than
failing outright.

A failing endpoint also records how long it took to fail. Without that, a
timed-out endpoint would keep its old 0 ms and `least_latency` would pick it
first forever.

`LLM_POOL_BUDGET` bounds the whole request. Three 45-second timeouts in a row
would otherwise mean a two-minute user wait; instead the pool stops at the
budget and reports an aggregated error:

```
all 3 LLM endpoint(s) failed after 76s; last error: request timed out after 45 seconds
```

### Observability

`GET /api/admin/system` returns per-endpoint health:

```json
"llm_pool": {
  "strategy": "least_latency",
  "endpoints": [
    {"name": "ep1", "model": "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning",
     "weight": 3, "requests": 1, "errors": 0, "consecutive_failures": 0,
     "available": true, "avg_latency_ms": 7760, "last_latency_ms": 7760}
  ]
}
```

The admin console shows the same numbers under **System**.

## 3. Measured providers

Every model below was run against the same four real photos and the same
2.5 KB production prompt, at `LLM_MAX_IMAGE_EDGE=768`, `temperature=0`. A run
counts as a *hit* when the first item's `category` matches the hand label, and
*fields* counts how many of the twelve localized strings
(`item_/category_/reason_/instructions_` × `zh/ms/ta`) came back non-empty.

| Provider | Model | Params | Calls | JSON | Hits | Median | Fields | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Ollama Cloud | `gemma4:31b` | 31B dense | 8 | 8/8 | 8/8 | 2.5 s | 12/12 | **best** |
| Ollama Cloud | `gemma4:31b-cloud` | same model | 2 | 2/2 | 2/2 | 2.4 s | 12/12 | free-plan alias |
| NVIDIA NIM | `nvidia/nemotron-3-nano-omni-30b-a3b-reasoning` | 30B MoE / 3B active | 4 | 4/4 | 4/4 | 6.7 s | 12/12 | good |
| OpenRouter | `nvidia/nemotron-3-nano-omni-…:free` | same model | 4 | 3/4 | 3/3 | 2.7 s | 12/12 | one 180 s hang |
| NVIDIA NIM | `nvidia/nemotron-3.5-super-vl-120b-a12b` | 120B MoE / 12B active | 4 | 4/4 | 4/4 | 7.5–84.7 s | 12/12 | correct, jittery |
| OpenRouter | `google/gemma-4-26b-a4b-it:free`, `gemma-4-31b-it:free` | 26B / 31B | 8 | 0/8 | — | — | — | **HTTP 429** |
| Ollama Cloud | `clef:27b` | 27B | 4 | 0/4 | — | — | — | **wrong API** |
| Ollama Cloud | `muse-spark-open`, `mimo-v2.6-flash`, `minimax-m3.1-flash`, `glm-5.3-flash` | — | — | 0 | — | — | — | **HTTP 402** |
| Ollama Cloud | `nemotron-3-nano:30b` | 30B | 2 | 0/2 | — | — | — | **no image input** |
| OpenRouter | `thinkingmachines/inkling:free` | — | 4 | 0/4 | — | — | — | **HTTP 403** |
| NVIDIA NIM | `nvidia/ising-1.5-31b` | 31B | — | bare array | — | — | — | format mismatch |
| NVIDIA NIM | `deepseek-ai/deepseek-v4.1-flash` | — | 1 | — | — | — | >300 s | unusable |

### Why the failures fail

These are provider-side answers, not configuration mistakes — worth recording
so the same models are not re-tried later:

- **OpenRouter free Gemma** — `429`, `limit_source: upstream_provider_shared_pool`.
  The free tier is a *shared* pool in front of Google AI Studio; it is exhausted
  independently of your own 20 req/min and 50 req/day allowance. Adding your own
  provider key is the documented remedy. Text-only requests fail identically, so
  this is not an image problem.
- **OpenRouter Inkling** — `403`: "only available on agentic harnesses".
- **Ollama `clef:27b`** — `400`: "is a decision model and only supports
  `/v1/systemone`". Not a chat model at all.
- **Ollama `muse-spark-open`, `mimo-v2.6-flash`, `minimax-m3.1-flash`,
  `glm-5.3-flash`** — `402`: "this model is not included in your free usage".
  The 402 body names `gemma4:31b-cloud` as the free-plan model, which matches
  the result above.
- **Ollama `nemotron-3-nano:30b`** — `400`: "does not support image input". The
  multimodal variant is the `-omni` one on NIM/OpenRouter.
- **NIM `ising-1.5-31b`** — returns a bare JSON array instead of the
  `{"results": […]}` object the parser expects.

## 4. Current configuration

```bash
LLM_POOL_ENABLED=1
LLM_STRATEGY=least_latency
LLM_POOL_BUDGET=75
LLM_POOL_FAILURE_THRESHOLD=2
LLM_POOL_COOLDOWN=90

# ep1  NIM        nemotron-3-nano-omni-30b-a3b-reasoning   weight 3  timeout 45
# ep2  NIM        nemotron-3.5-super-vl-120b-a12b          weight 1  timeout 45
# ep3  LAN        unsloth/Qwen3.6-35B-A3B-GGUF:UD-Q4_K_XL  weight 1  timeout 12
# ep4  Ollama     gemma4:31b                               weight 2  timeout 30
```

Under `least_latency` the weights do not matter; they are kept so switching to
`weighted` needs no further edit.

OpenRouter is deliberately **not** in the pool. Its free vision models either
429 on the shared upstream pool or hang, and a hanging endpoint that reports
0 ms costs a full timeout the first time `least_latency` tries it. The key stays
in `.env` for manual tests, and a commented `LLM_EP_5_*` block shows how to add
it.

### Failover observed in practice

Four classifications through the pool, in order:

| # | Wall time | Endpoint that answered |
| --- | --- | --- |
| 1 | 7.8 s | ep1 (NIM, 7.76 s) |
| 2 | 6.3 s | ep2 (NIM super-vl, 6.26 s) |
| 3 | 14.6 s | ep3 timed out at 12 s → **ep4** answered in 2.5 s |
| 4 | 2.5 s | ep4 (Ollama, now the fastest) |

Request 3 is the pool doing its job: the self-hosted endpoint was down, the
request still succeeded, and `least_latency` moved its traffic to the endpoint
that had just proven itself.

## 5. Can a 9B — or 3B — model carry this scenario?

Partly measured, partly not:

- **A 30B Mixture-of-Experts with only ~3B active parameters does the job.**
  `nemotron-3-nano-omni-30b-a3b-reasoning` activates about 3B parameters per
  token and returns all twelve localized fields correctly at 6.7 s. So the
  *compute per token* of a 3B-class model is enough for this task.
- **That is not the same as a dense 3B model.** A 3B dense VLM has roughly the
  same per-token cost but a far smaller knowledge and language store, and the
  task needs fluent 简体中文, Bahasa Melayu and தமிழ் plus Singapore's bin rules.
  No dense model under 26B was measured, because none was reachable for free:
  the smallest free vision model on OpenRouter is `gemma-4-26b-a4b-it:free`
  (26B total, ~4B active) and it was rate limited on every attempt.
- **What is measured is that 31B dense is both the most accurate and the
  fastest option found** — faster than the 30B MoE on NIM, and much faster than
  the 120B MoE.

Recommendation: do not design around a 3B model. If an offline or on-device
path is ever needed, benchmark `Qwen3-VL-4B`-class models against
`test-cases/` before committing; the localized fields and the bin rules are what
small models usually lose first.

## 6. Adding a provider

1. Confirm the endpoint is OpenAI-compatible:
   `GET <base>/models` with `Authorization: Bearer <key>`.
2. Send one real photo and the real prompt before trusting it. Catalogue
   listings do not prove image support (`nemotron-3-nano:30b`) or free-tier
   entitlement (`muse-spark-open`).
3. Add the block:

   ```bash
   LLM_EP_5_BASE_URL=https://example.com/v1
   LLM_EP_5_MODEL=vendor/model-name
   LLM_EP_5_KEY_ENV=EXAMPLE_KEY_1
   LLM_EP_5_WEIGHT=1
   LLM_EP_5_TIMEOUT=30
   ```

4. Restart and check the log line
   `LLM pool endpoint registered endpoint=ep5 model=…`, then
   `GET /api/admin/system` for `available: true`.

## 7. Runtime model selection (no restart)

An operator can pin the pool to a subset of endpoints from the Control Room
(**System → Model services**) or via the API, and the change takes effect on the
next request — no restart.

- **Default (auto).** Every endpoint is eligible; the configured strategy
  (`least_latency` / `weighted` / `round_robin`) decides which one answers, and
  the circuit breaker still takes a broken endpoint out of rotation.
- **Manual pin.** Tick the endpoints to keep; the rest are excluded even while
  healthy. A single ticked box means "only this one, always".

The two calls:

```bash
# Only ep4 (Ollama gemma4:31b) from now on.
curl -X PUT http://localhost:3006/api/admin/llm/pool \
  -H 'Content-Type: application/json' -d '{"enabled":["ep4"]}'

# Back to automatic selection (all endpoints, strategy decides).
curl -X PUT http://localhost:3006/api/admin/llm/pool \
  -H 'Content-Type: application/json' -d '{"enabled":[]}'
```

`GET /api/admin/llm/pool` returns the same `PoolStats` as
`GET /api/admin/system` (and `SystemInfo.llm_pool`), with `manual: true` once a
pin is active and `enabled: false` on the deselected endpoints.

The selection is persisted to `settings/llm-pool.json` under
`ECORIGHT_DATA_DIR`, so a restart keeps the operator's choice instead of silently
re-enabling every model. Sending `{"enabled":[]}` writes an empty list, which the
pool reads as "every endpoint"; names that no longer exist in `.env` are dropped
on load so removing an `LLM_EP_n` block can never leave the pool with nothing to
call.

`PUT /api/admin/llm/pool` rejects unknown endpoint names with `400` and does not
change the running selection.
