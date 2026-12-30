#!/usr/bin/env bash
# End-to-end smoke test for a running EcoRight API.
#
# Usage:
#   scripts/smoke-test.sh [base_url] [admin_token]
#   ADMIN_TOKEN=... scripts/smoke-test.sh http://localhost:3006
#
# It creates one scan, exercises history/feedback/conversation, checks admin
# auth and export, then deletes ONLY the scan it created.

set -uo pipefail

BASE="${1:-http://localhost:3006}"
TOKEN="${2:-${ADMIN_TOKEN:-}}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0

ok()   { PASS=$((PASS + 1)); printf '  \033[32mPASS\033[0m %s\n' "$1"; }
bad()  { FAIL=$((FAIL + 1)); printf '  \033[31mFAIL\033[0m %s\n' "$1"; }
info() { printf '  ---- %s\n' "$1"; }

json_get() {
  python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d.get(sys.argv[2], ""))' "$1" "$2" 2>/dev/null
}

json_count() {
  python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d.get(sys.argv[2]) or []))' "$1" "$2" 2>/dev/null
}

json_has() {
  python3 -I -c '
import json,sys
d=json.load(open(sys.argv[1]))
key=sys.argv[2]; val=sys.argv[3]
items=d.get("items") or []
print("yes" if any(i.get(key)==val for i in items) else "no")
' "$1" "$2" "$3" 2>/dev/null
}

# ---------------------------------------------------------------- prerequisites
if ! command -v curl >/dev/null 2>&1; then
  echo "curl is required" >&2
  exit 2
fi
if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 is required" >&2
  exit 2
fi

echo "EcoRight smoke test"
echo "  base:  $BASE"
if [[ -n "$TOKEN" ]]; then echo "  token: set"; else echo "  token: not set"; fi
echo

# Generate a valid 1x1 PNG (including CRCs) without external image tools.
python3 -I - "$TMP/sample.png" <<'PYPNG'
import struct, sys, zlib
from pathlib import Path
def chunk(kind, data):
    return struct.pack('!I', len(data)) + kind + data + struct.pack('!I', zlib.crc32(kind + data))
Path(sys.argv[1]).write_bytes(
    b'\x89PNG\r\n\x1a\n'
    + chunk(b'IHDR', struct.pack('!IIBBBBB', 1, 1, 8, 2, 0, 0, 0))
    + chunk(b'IDAT', zlib.compress(b'\x00\x00\xff\x00')) + chunk(b'IEND', b''))
PYPNG

if [[ ! -s "$TMP/sample.png" ]]; then
  echo "could not create sample image" >&2
  exit 2
fi

# ---------------------------------------------------------------- health
echo "[health]"
CODE="$(curl -sS -o "$TMP/health.txt" -w '%{http_code}' "$BASE/health" 2>/dev/null)"
if [[ "$CODE" == "200" ]]; then ok "GET /health -> 200"; else bad "GET /health -> $CODE"; fi

# ---------------------------------------------------------------- classify
echo "[classify]"
SESSION="smoke-$(date +%s)-$$"
CODE="$(curl -sS -o "$TMP/classify.json" -w '%{http_code}' \
  -X POST "$BASE/api/classify?lang=en" \
  -H "X-Session-Id: $SESSION" \
  -H "X-Platform: smoke" \
  -H "X-App-Version: smoke-test" \
  -H "X-Training-Consent: true" \
  -F "image=@$TMP/sample.png;type=image/png" \
  -F "text=smoke test item" 2>/dev/null)"

RECORD_ID="$(json_get "$TMP/classify.json" record_id)"
FILE_ID="$(json_get "$TMP/classify.json" file_id)"
RESULTS="$(json_count "$TMP/classify.json" results)"

if [[ "$CODE" == "200" ]]; then ok "POST /api/classify -> 200"; else bad "POST /api/classify -> $CODE"; fi
if [[ -n "$RECORD_ID" ]]; then ok "record_id returned"; else bad "record_id missing"; fi
if [[ -n "$FILE_ID" ]]; then ok "file_id returned"; else bad "file_id missing"; fi
if [[ "${RESULTS:-0}" -ge 1 ]]; then ok "results returned ($RESULTS)"; else bad "no results"; fi

# ---------------------------------------------------------------- history
echo "[history]"
CODE="$(curl -sS -o "$TMP/history.json" -w '%{http_code}' \
  -H "X-Session-Id: $SESSION" \
  "$BASE/api/history?limit=200" 2>/dev/null)"
if [[ "$CODE" == "200" ]]; then ok "GET /api/history -> 200"; else bad "GET /api/history -> $CODE"; fi
if [[ -n "$FILE_ID" && "$(json_has "$TMP/history.json" file_id "$FILE_ID")" == "yes" ]]; then
  ok "new scan appears in history"
else
  bad "new scan missing from history"
fi

# The history image is readable only by the owning session, and uploads/ is
# never served as a directory.
CODE="$(curl -sS -o "$TMP/history-image.bin" -w '%{http_code}' \
  "$BASE/api/history/$FILE_ID/image?session_id=$SESSION" 2>/dev/null)"
if [[ "$CODE" == "200" && -s "$TMP/history-image.bin" ]]; then
  ok "GET history image (owner) -> 200"
else
  bad "GET history image (owner) -> $CODE"
fi
CODE="$(curl -sS -o /dev/null -w '%{http_code}' \
  "$BASE/api/history/$FILE_ID/image?session_id=not-the-owner" 2>/dev/null)"
if [[ "$CODE" == "404" ]]; then ok "history image (foreign session) -> 404"; else bad "history image (foreign session) -> $CODE"; fi
CODE="$(curl -sS -o /dev/null -w '%{http_code}' "$BASE/uploads/metadata.json" 2>/dev/null)"
if [[ "$CODE" == "404" ]]; then ok "uploads directory is not served -> 404"; else bad "uploads directory is exposed -> $CODE"; fi

# The privacy policy is required by both app stores and must be public.
CODE="$(curl -sS -o "$TMP/privacy.html" -w '%{http_code}' "$BASE/privacy" 2>/dev/null)"
if [[ "$CODE" == "200" && "$(grep -c 'Privacy Policy' "$TMP/privacy.html" 2>/dev/null || true)" -ge 1 ]]; then
  ok "GET /privacy -> 200"
else
  bad "GET /privacy -> $CODE"
fi
# Evaluation is offline only; the HTTP surface must stay gone.
CODE="$(curl -sS -o /dev/null -w '%{http_code}' "$BASE/api/evaluate/jobs" 2>/dev/null)"
if [[ "$CODE" == "404" ]]; then ok "/api/evaluate removed -> 404"; else bad "/api/evaluate still routed -> $CODE"; fi

# ---------------------------------------------------------------- feedback
echo "[feedback]"
CODE="$(curl -sS -o "$TMP/feedback.json" -w '%{http_code}' \
  -X POST "$BASE/api/feedback" \
  -H "Content-Type: application/json" \
  -d "{\"record_id\":\"$RECORD_ID\",\"file_id\":\"$FILE_ID\",\"session_id\":\"$SESSION\",\"rating\":\"up\",\"comment\":\"smoke test\"}" 2>/dev/null)"
if [[ "$CODE" == "200" && "$(json_get "$TMP/feedback.json" success)" == "True" ]]; then
  ok "POST /api/feedback -> 200"
else
  bad "POST /api/feedback -> $CODE"
fi

# ---------------------------------------------------------------- conversation
echo "[conversation]"
CODE="$(curl -sS -o "$TMP/conversation.json" -w '%{http_code}' \
  -X POST "$BASE/api/conversation" \
  -H "Content-Type: application/json" \
  -d "{\"session_id\":\"$SESSION\",\"record_id\":\"$RECORD_ID\",\"role\":\"user\",\"content\":\"smoke test question\",\"platform\":\"smoke\"}" 2>/dev/null)"
if [[ "$CODE" == "200" && "$(json_get "$TMP/conversation.json" success)" == "True" ]]; then
  ok "POST /api/conversation -> 200"
else
  bad "POST /api/conversation -> $CODE"
fi

# ---------------------------------------------------------------- admin
echo "[admin]"
if [[ -n "$TOKEN" ]]; then
  CODE="$(curl -sS -o "$TMP/stats.json" -w '%{http_code}' \
    -H "X-Admin-Token: $TOKEN" "$BASE/api/admin/dataset/stats" 2>/dev/null)"
  if [[ "$CODE" == "200" ]]; then ok "admin stats with token -> 200"; else bad "admin stats with token -> $CODE"; fi

  CODE="$(curl -sS -o "$TMP/system.json" -w '%{http_code}' \
    -H "X-Admin-Token: $TOKEN" "$BASE/api/admin/system" 2>/dev/null)"
  if [[ "$CODE" == "200" ]]; then ok "admin system with token -> 200"; else bad "admin system with token -> $CODE"; fi

  CODE="$(curl -sS -o /dev/null -w '%{http_code}' \
    -H "X-Admin-Token: ${SESSION}-wrong" "$BASE/api/admin/dataset/stats" 2>/dev/null)"
  if [[ "$CODE" == "401" ]]; then
    ok "admin rejects wrong token -> 401"
  else
    bad "admin accepted wrong token or returned an unexpected status: $CODE"
  fi

  CODE="$(curl -sS -D "$TMP/export.headers" -o "$TMP/export.jsonl" -w '%{http_code}' \
    -H "X-Admin-Token: $TOKEN" "$BASE/api/admin/dataset/export?format=jsonl" 2>/dev/null)"
  LINES="$(wc -l < "$TMP/export.jsonl" | tr -d ' ')"
  if [[ "$CODE" == "200" && "${LINES:-0}" -ge 1 ]]; then
    ok "dataset export -> 200 ($LINES lines)"
  else
    bad "dataset export -> $CODE ($LINES lines)"
  fi

  if [[ -n "$FILE_ID" ]]; then
    CODE="$(curl -sS -o "$TMP/admin-image.bin" -w '%{http_code}' \
      -H "X-Admin-Token: $TOKEN" "$BASE/api/admin/images/$FILE_ID" 2>/dev/null)"
    if [[ "$CODE" == "200" && -s "$TMP/admin-image.bin" ]]; then
      ok "admin image (token) -> 200"
    else
      bad "admin image (token) -> $CODE"
    fi
    CODE="$(curl -sS -o /dev/null -w '%{http_code}' \
      "$BASE/api/admin/images/$FILE_ID" 2>/dev/null)"
    if [[ "$CODE" == "401" ]]; then
      ok "admin image without token -> 401"
    else
      bad "admin image without token -> $CODE"
    fi
  fi
else
  CODE="$(curl -sS -o "$TMP/stats.json" -w '%{http_code}' "$BASE/api/admin/dataset/stats" 2>/dev/null)"
  if [[ "$CODE" == "401" ]]; then
    info "admin requires a token (set ADMIN_TOKEN to test it)"
  elif [[ "$CODE" == "200" ]]; then
    info "admin is open (ADMIN_TOKEN not configured)"
  else
    bad "admin stats -> $CODE"
  fi
fi

# ---------------------------------------------------------------- cleanup
echo "[cleanup]"
if [[ -n "$FILE_ID" ]]; then
  CODE="$(curl -sS -o "$TMP/delete.json" -w '%{http_code}' \
    -H "X-Session-Id: $SESSION" \
    -X DELETE "$BASE/api/history/$FILE_ID" 2>/dev/null)"
  if [[ "$CODE" == "200" ]]; then ok "DELETE /api/history/$FILE_ID -> 200"; else bad "cleanup delete -> $CODE"; fi
else
  info "no file_id, skipping cleanup"
fi

echo
echo "result: $PASS passed, $FAIL failed"
[[ "$FAIL" -eq 0 ]] || exit 1
