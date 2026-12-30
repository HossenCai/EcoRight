#!/usr/bin/env bash
# Explicit, thin local build entry point. Never install, deploy or bump versions.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="$ROOT/mobile/ecoright-mobile"
usage() {
  printf '%s\n' \
    'Usage: scripts/build-public.sh TARGET [-- TARGET_OPTIONS]' \
    '  api                         cargo build --locked --release -p ecoright-api' \
    '  web [--out DIR]             versioned ZIP, checksums and license notices' \
    '  android [OPTIONS]           android-build.sh (no install or version bump)' \
    '  ios-export [--out DIR]      Expo JS/assets only; NOT an IPA' \
    '  ios-simulator               print an explicit local build command only' \
    'Dependencies must already be installed. No default/all target.'
}
[[ $# -gt 0 ]] || { usage >&2; exit 1; }
TARGET="$1"; shift
[[ "${1:-}" != -- ]] || shift
case "$TARGET" in
  -h|--help) usage; exit 0 ;;
  api|web|android|ios-export|ios-simulator) ;;
  *) printf 'error: unknown target %s\n' "$TARGET" >&2; usage >&2; exit 1 ;;
esac
# Validate target arguments before invoking tools or creating output directories.
case "$TARGET" in
  api|ios-simulator) [[ $# -eq 0 ]] || { printf '%s\n' 'error: target takes no options' >&2; exit 1; } ;;
  android)
    for arg in "$@"; do
      case "$arg" in
        --install|--install-only|--bump|--install=*|--install-only=*|--bump=*)
          printf '%s\n' 'error: build-public never installs or bumps versions; use project-version.py set explicitly' >&2; exit 1 ;;
      esac
    done ;;
esac
python3 -B "$ROOT/scripts/project-version.py" check
VERSION="$(python3 -B "$ROOT/scripts/project-version.py" get)"
case "$TARGET" in
  api) cd "$ROOT"; exec cargo build --locked --release -p ecoright-api ;;
  web) exec bash "$ROOT/scripts/release-web.sh" "$@" ;;
  android) exec bash "$ROOT/scripts/android-build.sh" "$@" ;;
  ios-export)
    OUT="$ROOT/builds/ios-export-$VERSION"
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --out) [[ $# -ge 2 && -n "$2" && "$2" != -* ]] || { printf '%s\n' 'error: --out requires a directory' >&2; exit 1; }; OUT="$2"; shift 2 ;;
        *) printf 'error: unknown ios-export option: %s\n' "$1" >&2; exit 1 ;;
      esac
    done
    [[ "$OUT" == /* ]] || OUT="$PWD/$OUT"
    [[ -x "$APP_DIR/node_modules/.bin/expo" ]] || { printf '%s\n' 'error: install mobile dependencies explicitly first (npm ci)' >&2; exit 1; }
    cd "$APP_DIR"
    printf '%s\n' 'Exporting iOS JavaScript/assets only. No native binary, signing or IPA is produced.'
    exec ./node_modules/.bin/expo export --platform ios --output-dir "$OUT" ;;
  ios-simulator)
    printf '%s\n' 'Not executed. Requires compatible macOS, Xcode, CocoaPods and installed mobile dependencies.'
    printf 'cd %q && ./node_modules/.bin/expo run:ios --device --no-install\n' "$APP_DIR"
    printf '%s\n' 'Select an iOS simulator, not a physical device. This is not an IPA/archive/distribution build.' ;;
esac
