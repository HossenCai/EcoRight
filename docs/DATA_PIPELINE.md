# EcoRight — Training Data Pipeline

Last updated: 2026-10-29 · schema `1.0`

EcoRight does not train models itself. With explicit training consent (the
default is opt-in), classification records can be exported for future training,
evaluation or fine-tuning. Operational uploads and classification history are
stored even without training consent, until the scan is deleted.

## 1. What is stored

Operational uploads are separate from the consent-gated training dataset:

| Data | Where | Notes |
| --- | --- | --- |
| Original image | `uploads/YYYY-MM/{file_id}.jpg` | Bytes exactly as uploaded (after client compression). |
| Image sidecar | `uploads/YYYY-MM/{file_id}.json` | Upload metadata + the classification result, used to replay history. |
| Training record | `dataset/records/YYYY-MM.jsonl` | One line per eligible request, including failures; consent required by default. |
| User feedback / correction | `dataset/feedback.jsonl` | Only for a consented training record owned by the session; never overwrites the model output. |
| Conversation turns | `dataset/conversations/YYYY-MM.jsonl` | Follow-up turns for a consented training record owned by the session. |

All paths are rooted at `ECORIGHT_DATA_DIR` (default: the process working
directory). Point it at a persistent volume in production.

## 2. Record schema

Each JSONL line is a `ClassificationRecord` (`crates/ecoright-api/src/models/dataset.rs`):

```json
{
  "schema_version": "1.0",
  "record_id": "rec_01J9...",
  "file_id": "550e8400-e29b-41d4-a716-446655440000",
  "session_id": "sess_01J9...",
  "user_id": null,
  "platform": "ios",
  "app_version": "0.1.0",
  "language": "en",
  "created_at": "2026-10-29T12:34:56.789Z",
  "image": {
    "file_id": "550e8400-e29b-41d4-a716-446655440000",
    "stored_path": "uploads/2026-10/550e8400-e29b-41d4-a716-446655440000.jpg",
    "mime_type": "image/jpeg",
    "file_size": 184320,
    "original_filename": "bottle.jpg"
  },
  "user_input": {
    "text_query": "Can I recycle this with the cap on?",
    "voice_transcript": null
  },
  "llm": {
    "provider": "openai",
    "model": "gpt-4o",
    "prompt_strategy": "single_step",
    "prompt": "<full prompt sent to the model>",
    "raw_response": "<verbatim model output>",
    "latency_ms": 2410
  },
  "result": {
    "success": true,
    "items": [
      {
        "item": "plastic bottle",
        "item_zh": "塑料瓶",
        "category": "Recyclable",
        "category_zh": "可回收物",
        "bin": "Blue bin",
        "bin_color": "blue",
        "reason": "Clean plastic bottles can be recycled.",
        "reason_zh": "干净的塑料瓶可以回收。",
        "instructions": "Empty, rinse, cap on.",
        "instructions_zh": "倒空、冲洗，瓶盖可保留。",
        "confidence": 0.94
      }
    ],
    "item_count": 1,
    "avg_confidence": 0.94,
    "error": null
  },
  "training_consent": true,
  "client_meta": {
    "client_id": "...",
    "device_model": "iPhone16,2",
    "os_version": "18.0",
    "user_agent": "..."
  }
}
```

### Feedback event

```json
{
  "schema_version": "1.0",
  "feedback_id": "fb_01J9...",
  "record_id": "rec_01J9...",
  "file_id": "550e8400-...",
  "session_id": "sess_01J9...",
  "rating": "down",
  "corrected_item": "plastic bottle",
  "corrected_category": "Non-recyclable",
  "corrected_bin": "Green bin",
  "comment": "Bottle still had liquid inside.",
  "created_at": "2026-10-29T12:36:02.113Z"
}
```

A record plus its later feedback form a supervised pair: model output as the
prediction, feedback as the human label. Because feedback is separate, the
original prediction is preserved for error analysis.

### Conversation turn

```json
{
  "schema_version": "1.0",
  "turn_id": "turn_01J9...",
  "session_id": "sess_01J9...",
  "record_id": "rec_01J9...",
  "role": "user",
  "content": "What about the cap?",
  "language": "en",
  "platform": "web",
  "created_at": "2026-10-29T12:35:10.000Z",
  "meta": null
}
```

## 3. Consent

- Clients send `X-Training-Consent: true|false` (or the `consent` form field).
- If the header is absent, `ECORIGHT_DEFAULT_CONSENT` applies (default
  `false`). Consent is opt-in: an omitted header never enables training use.
- Records are written only when consent is granted. Without it the scan is
  still classified and kept for the uploader's own history, but no training
  record is created.
- `ECORIGHT_STORE_UNCONSENTED=true` disables that guard. Use it only for an
  internal dataset that never serves real users.
- `training_consent` is stored per record. **Exports used for training must
  filter on it** (`?consent_only=true`).

## 4. Privacy and deletion

Deleting a scan (`DELETE /api/history/:file_id` or `DELETE /api/history`) removes:

1. the image file, its sidecar and the matching aggregate upload-metadata entry;
2. every dataset record with that `file_id`;
3. conversation turns linked to those `record_id`s;
4. feedback linked to those `record_id`s.

`DELETE /api/admin/dataset/records/:record_id` deletes a single record and its
linked conversation/feedback. Images are left in place unless the matching
history endpoint is used.

Do not treat JSONL as immutable forever: rewrite the affected month file when a
record is deleted (the service does this under the write lock).

## 5. Access and export

All admin endpoints require `X-Admin-Token: $ADMIN_TOKEN`. Query-string admin
tokens are no longer accepted, including for images; use a header-bearing fetch
and Blob URL for browser previews:

```bash
# Aggregate counts
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  http://localhost:3006/api/admin/dataset/stats

# Page through records
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/records?limit=50&offset=0&platform=ios&consent_only=true"

# Export consented training records as JSONL (one record per line)
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/export?format=jsonl&from=2026-10-01&to=2026-10-31&consent_only=true" \
  -o ecoright-2026-10.jsonl

# Complete backup as a JSON array (not a consent-filtered training export)
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/export?format=json" -o ecoright.json
```

The export response includes `x-record-count` and a `Content-Disposition`
filename. `from`/`to` accept `YYYY-MM-DD` or RFC3339.

## 6. Preparing a training set

1. Export a date range with `consent_only=true`.
2. Join feedback by `record_id`; keep only records whose latest feedback is a
   correction or a negative rating for hard-example mining.
3. Download images referenced by `image.stored_path` from the data volume.
4. Build pairs:
   - **SFT**: `(image, user_input.text_query) → result.items` (or corrected
     labels where feedback exists).
   - **Preference**: `chosen = corrected result`, `rejected = original result`.
   - **Failure analysis**: `result.success = false` records capture provider
     errors, timeouts and parse failures.
5. Deduplicate by `file_id`; drop records where `llm.prompt` or
   `llm.raw_response` is missing if the training format needs them.

## 7. Retention and backup

- `dataset/` and `uploads/` are runtime data and are **not** committed.
- Back up together — a record without its image is not usable for training.
- Define and disclose a retention period matching your deployed privacy policy.
  Deleting a scan must remove its image and linked records, feedback and conversation
  turns; do not retain labels indefinitely after a user deletion.
- Source exports are not data backups. Use the selected deployment's backup tool
  and keep encrypted backups outside the source tree.

## 8. Limits and next steps

Current implementation is deliberately simple: append-only files, one process,
serialised writes. Its capacity must be measured on the target host; no load capacity is promised.
Before scaling:

- move to SQLite/PostgreSQL with an index on `(file_id, session_id, created_at)`;
- move images to object storage with signed URLs;
- add a compaction job (JSONL → Parquet) for training;
- add per-user export/delete endpoints (data-subject access requests);
- add encryption at rest and audit logging for admin exports.
