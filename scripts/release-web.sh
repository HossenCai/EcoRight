#!/usr/bin/env bash
# Package the static web app for a release.
#
# Usage:
#   scripts/release-web.sh
#
# Produces:
#   builds/ecoright-web-<version>.zip
#   builds/ecoright-web-<version>.zip.sha256
#   builds/ecoright-web-<version>.manifest.txt
#
# The zip contains web/ plus the code/content licenses, trademark terms and
# third-party notices at the archive root. It is not a consumer-only web root.
#
# Deploying is a separate step: deploy/pi/deploy.sh copies web/ over the top.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

OUT="$ROOT/builds"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) [[ $# -ge 2 && -n "$2" && "$2" != -* ]] || { printf '%s\n' 'error: --out requires a directory' >&2; exit 1; }; OUT="$2"; shift 2 ;;
    -h|--help) printf '%s\n' 'Usage: scripts/release-web.sh [--out DIR]'; exit 0 ;;
    *) printf 'error: unknown argument: %s\n' "$1" >&2; exit 1 ;;
  esac
done
python3 -B "$ROOT/scripts/project-version.py" check
VERSION="$(python3 -B "$ROOT/scripts/project-version.py" get)"

echo "==> web release $VERSION"

# Syntax check before packaging; a broken app.js would 200 but render nothing.
node --check web/assets/app.js
node --check web/admin/admin.js
echo "  syntax ok"

NOTICES=(LICENSE-MIT LICENSE-APACHE LICENSE-CONTENT TRADEMARKS.md THIRD_PARTY_NOTICES.md)
for notice in "${NOTICES[@]}"; do
  if [ ! -s "$ROOT/$notice" ]; then
    printf 'error: missing or empty release notice: %s\n' "$notice" >&2
    exit 1
  fi
done

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
ZIP="$OUT/ecoright-web-$VERSION.zip"
rm -f "$ZIP" "$ZIP.sha256"

# -X drops extra file attributes so two runs on different machines match.
zip -r -q -X "$ZIP" \
  web/index.html \
  web/assets \
  web/admin \
  web/site \
  web/privacy.html \
  "${NOTICES[@]}"

# Fail the release if any required notice did not make it into the archive.
for notice in "${NOTICES[@]}"; do
  unzip -p "$ZIP" "$notice" | cmp - "$ROOT/$notice"
done

# Record the checksum next to the archive so a deployed copy can be verified.
(cd "$OUT" && shasum -a 256 "$(basename "$ZIP")" > "$(basename "$ZIP").sha256")

SIZE_BYTES="$(wc -c < "$ZIP" | tr -d ' ')"
SIZE_KB=$(( (SIZE_BYTES + 512) / 1024 ))
SHA="$(cut -d' ' -f1 "$ZIP.sha256")"
COUNT="$(unzip -Z1 "$ZIP" | grep -v '/$' | wc -l | tr -d ' ')"

{
  echo "artifact: ecoright-web-$VERSION.zip"
  echo "version:  $VERSION"
  echo "files:    $COUNT"
  echo "size:     ${SIZE_KB} KB (${SIZE_BYTES} bytes)"
  echo "sha256:   $SHA"
  echo "built:    $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
} | tee "$OUT/ecoright-web-$VERSION.manifest.txt"

echo
echo "Output: $ZIP"
echo "Packaging only; no deployment was performed."
