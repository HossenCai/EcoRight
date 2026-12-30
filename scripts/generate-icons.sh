#!/usr/bin/env bash
# Render app/site/store brand assets locally; no downloads or font outlines.
# Usage: scripts/generate-icons.sh [--mobile-only]
# Requires rsvg-convert (librsvg), Python 3; existing Android projects also
# require Node.js and the installed mobile dependencies for native image sync.
# Sources: brand/icon{,-adaptive,-rounded,-dark}.svg,
#          web/site/assets/hero.svg, docs/store/assets/feature-graphic.svg.
# Edit SVG sources, never the generated PNGs. See brand/README.md.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BRAND="$ROOT/brand"
MOBILE_ONLY=0
case "${1:-}" in
  '') ;;
  --mobile-only) MOBILE_ONLY=1; shift ;;
  *) printf 'error: usage: %s [--mobile-only]\n' "$0" >&2; exit 1 ;;
esac
[[ $# -eq 0 ]] || { printf 'error: unexpected argument: %s\n' "$1" >&2; exit 1; }
RSVG="$(command -v rsvg-convert || true)"
PYTHON="$(command -v python3 || true)"
if [[ -z "$RSVG" || -z "$PYTHON" ]]; then
  printf '%s\n' 'error: install librsvg (rsvg-convert) and Python 3 before rendering.' >&2
  exit 1
fi
SOURCES=(brand/icon.svg brand/icon-adaptive.svg brand/icon-rounded.svg)
if [[ "$MOBILE_ONLY" -eq 0 ]]; then
  SOURCES+=(brand/icon-dark.svg web/site/assets/hero.svg docs/store/assets/feature-graphic.svg)
fi
for f in "${SOURCES[@]}"; do
  [[ -f "$ROOT/$f" ]] || { printf 'error: missing %s\n' "$ROOT/$f" >&2; exit 1; }
done

# Stage and validate everything before replacing any tracked output.
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/ecoright-icons.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
render() { # <source relative to ROOT> <width> <height> <output relative to ROOT>
  mkdir -p "$STAGE/$(dirname "$4")"
  "$RSVG" -w "$2" -h "$3" "$ROOT/$1" -o "$STAGE/$4"
  printf '  %-52s %sx%s\n' "$4" "$2" "$3"
}
printf '%s\n' '==> rendering'
render brand/icon.svg          1024 1024 mobile/ecoright-mobile/assets/icon.png
render brand/icon-adaptive.svg 1024 1024 mobile/ecoright-mobile/assets/adaptive-icon.png
render brand/icon-adaptive.svg 1024 1024 mobile/ecoright-mobile/assets/splash.png
render brand/icon-rounded.svg    64   64 mobile/ecoright-mobile/assets/favicon.png
if [[ "$MOBILE_ONLY" -eq 0 ]]; then
  render brand/icon-rounded.svg    32   32 web/assets/favicon-32.png
  render brand/icon.svg           180  180 web/assets/apple-touch-icon.png
  render brand/icon.svg           512  512 docs/store/assets/play-icon-512.png
  render web/site/assets/hero.svg 1200 800 web/site/assets/hero.png
  render docs/store/assets/feature-graphic.svg 1024 500 docs/store/assets/feature-graphic.png
fi

printf '%s\n' '==> verifying PNG dimensions and alpha channels'
"$PYTHON" -I - "$STAGE" "$MOBILE_ONLY" <<'PY'
from pathlib import Path
import struct
import sys

root = Path(sys.argv[1])
expected = {
    'mobile/ecoright-mobile/assets/icon.png': (1024, 1024, False),
    'mobile/ecoright-mobile/assets/adaptive-icon.png': (1024, 1024, True),
    'mobile/ecoright-mobile/assets/splash.png': (1024, 1024, True),
    'mobile/ecoright-mobile/assets/favicon.png': (64, 64, True),
    'web/assets/favicon-32.png': (32, 32, True),
    'web/assets/apple-touch-icon.png': (180, 180, False),
    'docs/store/assets/play-icon-512.png': (512, 512, False),
    'web/site/assets/hero.png': (1200, 800, False),
    'docs/store/assets/feature-graphic.png': (1024, 500, False),
}
for name, (width, height, alpha) in expected.items():
    if sys.argv[2] == '1' and not name.startswith('mobile/'):
        continue
    data = (root / name).read_bytes()
    if data[:8] != b'\x89PNG\r\n\x1a\n' or data[12:16] != b'IHDR':
        raise SystemExit(f'error: invalid PNG: {name}')
    w, h, depth, kind = struct.unpack('>IIBB', data[16:26])
    # librsvg emits direct RGB/RGBA PNGs. Reject palette and grayscale here.
    if (w, h) != (width, height) or depth != 8 or kind != (6 if alpha else 2):
        raise SystemExit(f'error: unexpected size/colour type: {name}: {w}x{h}, {depth=}, {kind=}')
    print(f'  {name}: {w}x{h}, {"RGBA" if alpha else "RGB"} — ok')
PY

OUTPUTS=(
  mobile/ecoright-mobile/assets/icon.png
  mobile/ecoright-mobile/assets/adaptive-icon.png
  mobile/ecoright-mobile/assets/splash.png
  mobile/ecoright-mobile/assets/favicon.png
)
if [[ "$MOBILE_ONLY" -eq 0 ]]; then
  mkdir -p "$STAGE/web/assets" "$STAGE/web/site/assets" "$STAGE/web/admin"
  cp "$BRAND/icon-rounded.svg" "$STAGE/web/assets/favicon.svg"
  cp "$BRAND/icon-rounded.svg" "$STAGE/web/site/assets/favicon.svg"
  cp "$BRAND/icon-dark.svg" "$STAGE/web/admin/favicon.svg"
  OUTPUTS+=(
    web/assets/favicon.svg web/assets/favicon-32.png web/assets/apple-touch-icon.png
    web/site/assets/favicon.svg web/site/assets/hero.png web/admin/favicon.svg
    docs/store/assets/play-icon-512.png docs/store/assets/feature-graphic.png
  )
fi
for f in "${OUTPUTS[@]}"; do
  mkdir -p "$ROOT/$(dirname "$f")"
  cp "$STAGE/$f" "$ROOT/$f"
done
printf '==> all %s derived assets updated\n' "${#OUTPUTS[@]}"
if [[ -d "$ROOT/mobile/ecoright-mobile/android" ]]; then
  node "$ROOT/scripts/sync-mobile-branding.cjs"
else
  printf '%s\n' '==> Android native directory absent; skipped (no native directories created)'
fi
if [[ "$MOBILE_ONLY" -eq 0 ]]; then
  "$PYTHON" -I "$ROOT/scripts/sync-web-branding.py"
fi
