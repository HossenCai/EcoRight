# EcoRight — HTTP API (English)

Source API reference · current version: see `Cargo.toml`

A condensed English reference. The authoritative, more detailed document is
[`docs/API.md`](../API.md) (Simplified Chinese); if the two disagree, that file
wins. Base URL in development: `http://localhost:3006`.

The native Python consumer static server on `8086` calls `3006` directly and
does not proxy APIs. Docker nginx (including macOS) serves the consumer app on
`8086` by default and proxies consumer API calls on the page's own origin,
including with a custom `WEB_PORT`. Mobile clients can explicitly use that
consumer API entry point too; admin routes remain on `3006`. The API container
also listens on `3006`; root/Pi/macOS nginx uses internal `80`, while VPS Docker nginx uses `8086`.

## Conventions

- JSON in, JSON out, except multipart uploads.
- All errors share one shape:

  ```json
  { "success": false, "error": "human readable", "error_code": "LLM_ERROR" }
  ```

- Error codes are stable and meant for branching:
  `MISSING_IMAGE`, `IMAGE_TOO_LARGE`, `UNSUPPORTED_TYPE`, `IMAGE_UNAVAILABLE`,
  `LLM_ERROR`, `INVALID_REQUEST`, `NOT_FOUND`, `RATE_LIMITED`.
- `lang` query parameter: `en` (default), `zh`, `ms`, `ta`.
- A scan belongs to a session. Clients send `X-Session-Id`; if absent the server
  generates one and returns it as `session_id`.
- `/api/admin/*` requires `X-Admin-Token: <ADMIN_TOKEN>`. If `ADMIN_TOKEN` is
  empty, startup fails. Only explicit `ECORIGHT_INSECURE_LOCAL_ADMIN=true` on a
  loopback listener permits unauthenticated local development.

Status codes: `200` ok, `400` bad request, `404` not found, `413` too large,
`415` unsupported type, `429` rate limited, `500` server error, `503` model
unavailable.

## Public endpoints

### `GET /health`

Returns the text `OK`. Use it for liveness checks.

### `POST /api/classify`

`multipart/form-data`:

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `image` | file | yes | JPEG or PNG, up to 10 MB |
| `text` | string | no | The user's question or note; it is carried into the prompt and must be answered in `reason` / `instructions` |
| `session_id` | string | no | Otherwise generated |
| `user_id` | string | no | Opaque client identifier |
| `platform` | string | no | `web`, `ios`, `android` |
| `app_version` | string | no | Recorded with the training record |
| `consent` | bool | no | Whether this scan may be stored for model improvement |
| `voice_transcript` | string | no | What the user said, if they used voice input |
| `client_meta` | string | no | JSON object, stored as-is |

Headers take precedence over form fields: `X-Session-Id`, `X-User-Id`,
`X-Platform`, `X-Training-Consent`.

Response:

```json
{
  "success": true,
  "file_id": "550e8400-...",
  "file_url": "/api/history/550e8400-.../image?session_id=9a7d...",
  "results": [{
    "item": "plastic bottle",
    "item_zh": "塑料瓶",
    "item_ms": "botol plastik",
    "item_ta": "பிளாஸ்டிக் பாட்டில்",
    "category": "Recyclable",
    "category_zh": "可回收物",
    "bin": "Blue bin",
    "bin_color": "blue",
    "reason": "Clean PET plastic can be recycled",
    "reason_zh": "干净的 PET 塑料可以回收",
    "instructions": "Empty, rinse and remove the label",
    "instructions_zh": "倒空、冲洗并撕掉标签",
    "confidence": 0.95
  }],
  "processing_time_ms": 2456,
  "record_id": "3f0c2b1a-...",
  "session_id": "9a7d...",
  "message": "Successfully classified 1 item(s)"
}
```

Item-specific bin labels and guidance come from the rule set, but category
enums and the category-to-colour mapping remain fixed in code. Failed model
calls write a dataset record with `success = false` only when dataset storage
is permitted by the training-consent settings; operational upload/history
storage is separate from consent.

### `POST /api/batch/classify`

Same fields, repeated `images` parts. Returns `total`, `completed`, `failed`
and one result per image.

### `GET /api/history`

Requires `X-Session-Id`; without it the response is an empty list, never the
global dataset. Query: `limit` (default 50, max 200), `offset`, `category`.

```json
{
  "success": true,
  "total": 25,
  "items": [{
    "file_id": "...",
    "file_url": "/api/history/.../image?session_id=...",
    "uploaded_at": "2026-11-22T10:30:00Z",
    "original_filename": "bottle.jpg",
    "file_size": 184320,
    "record_id": "...",
    "session_id": "...",
    "text_query": "Can I recycle this?",
    "category": "Recyclable",
    "results": [ ... ]
  }]
}
```

### `DELETE /api/history`

Clears every scan in the session: images, dataset records, conversation turns
and feedback.

### `GET /api/history/:file_id`

One history item, session-scoped.

### `GET /api/history/:file_id/image`

The scan image, session-scoped. Images are never served from a public
directory.

### `DELETE /api/history/:file_id`

Deletes one scan and everything derived from it.

### `POST /api/feedback`

```json
{
  "record_id": "3f0c2b1a-...",
  "session_id": "9a7d...",
  "rating": "down",
  "corrected_item": "plastic bottle",
  "corrected_category": "Recyclable",
  "corrected_bin": "Blue bin",
  "comment": "The cap goes in general waste"
}
```

Feedback is stored as a separate event; the model output is never overwritten.

### `POST /api/conversation`

Appends one turn of a follow-up conversation.

```json
{ "session_id": "9a7d...", "record_id": "3f0c2b1a-...", "role": "user",
  "content": "Can the cap go in too?", "language": "en", "platform": "ios" }
```

### `POST /api/events`

First-party usage statistics. Public, unauthenticated, fire-and-forget.

```json
{ "kind": "pageview", "path": "/", "referrer": "https://example.com/",
  "lang": "en", "platform": "web", "app_version": "0.1.0", "session_id": "9a7d..." }
```

`kind` is `pageview` (default) or `event`; `event` requires `name`. No IP
address, no raw User-Agent, no cookies are stored. Country comes from
Cloudflare's `CF-IPCountry`; device class is derived from the User-Agent.
At most 120 events per sender per minute. Appended to
`<data_root>/events/YYYY-MM.jsonl`.

### `GET /api/rules`

Query the loaded rules: `?item=plastic%20bottle&conditions=clean`.

### `GET /api/rules/all`

The full rule list as JSON.

## Admin endpoints

All require `X-Admin-Token`. Query-string admin tokens are no longer accepted;
older clients must migrate to headers. The admin UI fetches images with that
header and displays a Blob URL, rather than putting credentials in `<img>` URLs.
Consumer image URLs retain the `session_id` query fallback for compatibility.
Shipped nginx access logs use `$uri` without queries; image proxy locations
disable error logs to avoid echoing query credentials, and API traces omit
queries. External CDNs, custom proxies and monitoring must also suppress
sensitive query/referrer logs and authentication headers.

| Endpoint | Purpose |
| --- | --- |
| `GET /api/admin/overview` | Counts, system info, ten most recent records |
| `GET /api/admin/system` | Version, uptime, model config, rule count, data root |
| `GET /api/admin/traffic?days=30` | Page views, visitors, events, classify rate, per-day series and breakdowns |
| `GET /api/admin/dataset/stats` | Records, consent, failures, sessions, feedback, images |
| `GET /api/admin/dataset/records` | Paged records (`limit`, `offset`, `from`, `to`, `platform`, `consent_only`, `session_id`) |
| `GET /api/admin/dataset/records/:record_id` | One record |
| `DELETE /api/admin/dataset/records/:record_id` | Delete a record and its derived data |
| `GET /api/admin/dataset/export` | Export as JSONL or JSON |
| `GET /api/admin/conversations` | Recent conversation turns |
| `GET /api/admin/images/:file_id` | One image; `X-Admin-Token` header only |
| `GET /api/admin/llm/pool` | Per-endpoint health, latency and hit counts |
| `PUT /api/admin/llm/pool` | Pin endpoints: `{"enabled":["ep4"]}`, or `{"enabled":[]}` to restore automatic selection |
| `GET /api/admin/rules` | Full rule document (rules + guidance) |
| `POST /api/admin/rules` | Create a rule |
| `PUT /api/admin/rules/:id` | Update a rule |
| `DELETE /api/admin/rules/:id` | Delete a rule |
| `PUT /api/admin/rules` | Replace the whole document |
| `GET /api/admin/rules/export` | Export the document |
| `POST /api/admin/rules/import` | Import (`replace` or `merge`) |
| `POST /api/admin/rules/reload` | Reload from disk |
| `PUT /api/admin/rules/guidance` | Replace the free-text operator guidance |

Rule edits take effect on the next classification; no restart is needed.

New dataset records take `llm.provider` and `llm.model` from the client used for
that call. Pool records also include `llm.endpoint` (for example, `ep2`): the
endpoint that succeeded after any failover, or the last attempted endpoint if
all attempts failed. Disabling an endpoint affects subsequent request selection
and does not rewrite history. Older versions wrote the global `LLM_MODEL` into
every record; that field alone cannot recover the actual model for those records.

## Rate limiting

Classification endpoints have **no built-in rate limiter**; `/api/events` has a separate per-sender ingestion limit. Public deployments should set
per-IP limits and a body-size cap in the reverse proxy or CDN, and treat a
classification request as a 10–60 second operation with retries on the client.

### Consent and deletion

Feedback and conversation responses include `stored`. Rows are written only
for an existing, consented training record owned by the supplied `session_id`;
otherwise the response is successful with `stored: false`. Deleted records
cannot receive new feedback or conversation rows.

Deleting a scan or clearing history removes its image, sidecar, aggregate
upload metadata, training record, feedback and conversation turns, including
related rows written by older releases for unconsented scans. Storage failures
return HTTP 500; the ownership sidecar is retained so cleanup can be retried.
Training consent does not control operational history retention: images and
results stay in history until deleted, as described in the privacy policy.

### Image input limits

Upload, classification and batch classification accept fully decodable JPEG
or PNG images only, with matching filename extensions. Each image must be at
most 10 MiB, 8192 pixels on either edge and 40 megapixels in total; decoding
uses a 256 MiB allocation budget. Text is limited to 1000 Unicode characters.
A batch accepts at most 10 images and validates all input before persisting any
of it. Invalid images return HTTP 400 before persistence or model inference.
The overall request-body ceiling remains 25 MiB (the reverse proxy may impose
a lower limit).
