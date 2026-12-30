#!/usr/bin/env bash
# Pre-submission checks for the App Store / Google Play release.
#
# Usage:
#   scripts/store-preflight.sh [public_base_url]
#
# The optional URL is the consumer entry point (for example
# https://app.ecoright.net). When given, the script also checks /health and
# /privacy from the public internet.
#
# It never prints secrets: the keystore check only reports whether the file
# exists.

set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

ok()   { PASS=$((PASS + 1)); printf '  \033[32mPASS\033[0m %s\n' "$1"; }
bad()  { FAIL=$((FAIL + 1)); printf '  \033[31mFAIL\033[0m %s\n' "$1"; }
warn() { WARN=$((WARN + 1)); printf '  \033[33mWARN\033[0m %s\n' "$1"; }

echo "EcoRight store preflight"
echo ""

# ---------------------------------------------------------------- placeholders
echo "[placeholders]"
# Only the build profiles block a build. Submit credentials are needed later,
# when uploading, so they are a warning rather than a failure.
if python3 -I -c "
import json, sys
cfg = json.load(open('mobile/ecoright-mobile/eas.json', encoding='utf-8'))
bad = [
    f'build.{name}.env.{key}'
    for name, profile in cfg.get('build', {}).items()
    for key, value in (profile.get('env') or {}).items()
    if 'REPLACE_WITH' in str(value)
]
for item in bad:
    print(item)
sys.exit(1 if bad else 0)
" >/tmp/ecoright-preflight-placeholders.log 2>&1; then
  ok "eas.json build profiles have no placeholders"
else
  bad "eas.json build env still has placeholders: $(tr '\n' ' ' </tmp/ecoright-preflight-placeholders.log)"
fi
if grep -q "REPLACE_WITH" mobile/ecoright-mobile/eas.json; then
  warn "submit credentials still contain REPLACE_WITH (needed only for eas submit)"
fi
if grep -Eq "\[OPERATOR NAME\]|\[CONTACT EMAIL\]|\[AI PROVIDER NAME\]" web/privacy.html; then
  bad "web/privacy.html still contains operator/contact/provider placeholders"
else
  ok "privacy policy has no placeholders"
fi

# ---------------------------------------------------------------- app config
echo "[app config]"
python3 -I - <<'PY'
import json, sys
path = 'mobile/ecoright-mobile/app.json'
try:
    cfg = json.load(open(path, encoding='utf-8'))['expo']
except Exception as exc:
    print(f'FAIL cannot read {path}: {exc}')
    sys.exit(1)

problems = []
ios = cfg.get('ios', {})
android = cfg.get('android', {})
info = ios.get('infoPlist', {})

if ios.get('supportsTablet') is not False:
    problems.append('ios.supportsTablet must be false for v1')
if 'NSAppTransportSecurity' in info:
    problems.append('ios.infoPlist must not contain NSAppTransportSecurity')
if 'NSPhotoLibraryAddUsageDescription' in info:
    problems.append('remove unused NSPhotoLibraryAddUsageDescription')
if 'NSLocalNetworkUsageDescription' in info:
    problems.append('remove NSLocalNetworkUsageDescription from store builds')
if ios.get('bundleIdentifier') != 'com.ecoright.mobile':
    problems.append('unexpected iOS bundleIdentifier')
if android.get('package') != 'com.ecoright.mobile':
    problems.append('unexpected Android package')
if 'android.permission.READ_MEDIA_IMAGES' not in android.get('blockedPermissions', []):
    problems.append('READ_MEDIA_IMAGES must be blocked')
if not ios.get('privacyManifests'):
    problems.append('ios.privacyManifests is missing')

if problems:
    for p in problems:
        print('FAIL ' + p)
    sys.exit(1)
print('PASS app.json store settings are correct')
PY
if [[ $? -eq 0 ]]; then PASS=$((PASS + 1)); else FAIL=$((FAIL + 1)); fi

# ---------------------------------------------------------------- packaging
echo "[packaging]"
if grep -q "COPY web/privacy.html" Dockerfile; then
  ok "Dockerfile ships web/privacy.html"
else
  bad "Dockerfile does not copy web/privacy.html"
fi
if grep -q 'cp -a "$ROOT/web" app/web' deploy/pi/deploy.sh; then
  ok "Pi deploy stages the whole web/ directory"
else
  warn "verify deploy/pi/deploy.sh still stages web/privacy.html"
fi

# ---------------------------------------------------------------- store assets
echo "[store assets]"
python3 -I - <<'PY'
import struct, sys

def png_size(path):
    with open(path, 'rb') as fh:
        head = fh.read(24)
    if head[:8] != b'\x89PNG\r\n\x1a\n' or head[12:16] != b'IHDR':
        raise ValueError('not a PNG')
    return struct.unpack('>II', head[16:24])

expected = {
    'docs/store/assets/play-icon-512.png': (512, 512),
    'docs/store/assets/feature-graphic.png': (1024, 500),
}
problems = []
for path, want in expected.items():
    try:
        got = png_size(path)
    except Exception as exc:
        problems.append(f'{path}: {exc}')
        continue
    if got != want:
        problems.append(f'{path}: expected {want[0]}x{want[1]}, got {got[0]}x{got[1]}')

for p in problems:
    print('FAIL ' + p)
if not problems:
    print('PASS store PNG dimensions are correct')
sys.exit(1 if problems else 0)
PY
if [[ $? -eq 0 ]]; then PASS=$((PASS + 1)); else FAIL=$((FAIL + 1)); fi

if [[ -f docs/store/listing.md ]]; then
  ok "store listing copy exists (docs/store/listing.md)"
else
  warn "docs/store/listing.md is missing; listing copy must be written before submission"
fi

if [[ -f web/site/index.html ]] && [[ "$(grep -c 'data-lang="' web/site/index.html)" -ge 4 ]]; then
  ok "support site exists with 4 languages (web/site/index.html)"
else
  warn "web/site/index.html missing or not 4-language; the store support URL would 404"
fi

# ---------------------------------------------------------------- signing
echo "[signing]"
if [[ -f mobile/ecoright-mobile/.credentials/keystore.properties ]]; then
  ok "Android release keystore is present (back it up offline)"
else
  warn "Android release keystore not found; Play uploads will need it"
fi

# ---------------------------------------------------------------- code checks
echo "[code checks]"
if cargo test -p ecoright-api --quiet >/tmp/ecoright-preflight-cargo.log 2>&1; then
  ok "cargo test -p ecoright-api"
else
  bad "cargo test failed (see /tmp/ecoright-preflight-cargo.log)"
fi

if (cd mobile/ecoright-mobile && npm run typecheck >/tmp/ecoright-preflight-tsc.log 2>&1); then
  ok "mobile typecheck"
else
  bad "mobile typecheck failed (see /tmp/ecoright-preflight-tsc.log)"
fi

if node --check web/assets/app.js >/dev/null 2>&1 && node --check web/admin/admin.js >/dev/null 2>&1; then
  ok "web JavaScript syntax"
else
  bad "web JavaScript syntax check failed"
fi

# ---------------------------------------------------------------- public URL
if [[ -n "${1:-}" ]]; then
  BASE="${1%/}"
  echo "[public endpoint] $BASE"
  CODE="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 15 "$BASE/health" 2>/dev/null || true)"
  if [[ "$CODE" == "200" ]]; then ok "$BASE/health -> 200"; else bad "$BASE/health -> ${CODE:-no response}"; fi
  CODE="$(curl -sS -o /tmp/ecoright-preflight-privacy.html -w '%{http_code}' --max-time 15 "$BASE/privacy" 2>/dev/null || true)"
  if [[ "$CODE" == "200" ]] && grep -q "Privacy Policy" /tmp/ecoright-preflight-privacy.html; then
    ok "$BASE/privacy -> 200"
  else
    bad "$BASE/privacy -> ${CODE:-no response}"
  fi
  CODE="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 15 "$BASE/api/admin/system" 2>/dev/null || true)"
  if [[ "$CODE" == "404" ]]; then
    ok "$BASE/api/admin/system is not exposed -> 404"
  else
    bad "$BASE/api/admin/system must return 404, got ${CODE:-no response}"
  fi
fi

echo ""
printf 'result: %d passed, %d failed, %d warnings\n' "$PASS" "$FAIL" "$WARN"
[[ "$FAIL" -eq 0 ]]
