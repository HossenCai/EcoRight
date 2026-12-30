#!/usr/bin/env bash
# One-command VPS release: validate config, back up, optionally stage an APK,
# rebuild API+Web, verify the running release, and roll back on verification failure.
set -euo pipefail

CALLER_DIR="$PWD"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
cd "$DIR"

usage() {
  printf '%s\n' \
    'Usage: sudo ./deploy/vps_docker/release.sh (--edge|--tunnel) [options]' \
    '  --apk|--artifact PATH   verify and stage an APK/IPA into the download volume and releases.json' \
    '  --distribution MODE     declared IPA distribution (ad-hoc or development; required for website IPA)' \
    '  --age-recipient age1... encrypted pre-deploy backup recipient (required unless --skip-backup)' \
    '  --skip-backup           explicitly skip the pre-deploy backup (only if a recent backup is already off-host)' \
    '  -h | --help' \
    'The script never prints secrets. It preserves .env, .api.env, data/ and downloads/.'
}

MODE=""
APK=""
DISTRIBUTION=""
AGE_RECIPIENT=""
SKIP_BACKUP=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --edge|--tunnel)
      [[ -z "$MODE" ]] || { printf '%s\n' 'error: choose only one of --edge or --tunnel' >&2; exit 2; }
      MODE="$1"; shift ;;
    --apk|--artifact)
      [[ $# -ge 2 && -n "$2" && "$2" != -* ]] || { printf '%s\n' 'error: --apk/--artifact requires a file path' >&2; exit 2; }
      APK="$2"; shift 2 ;;
    --distribution)
      [[ $# -ge 2 && -n "$2" && "$2" != -* ]] || { printf '%s\n' 'error: --distribution requires ad-hoc or development' >&2; exit 2; }
      DISTRIBUTION="$2"; shift 2 ;;
    --age-recipient)
      [[ $# -ge 2 && -n "$2" && "$2" != -* ]] || { printf '%s\n' 'error: --age-recipient requires an age1... public key' >&2; exit 2; }
      AGE_RECIPIENT="$2"; shift 2 ;;
    --skip-backup) SKIP_BACKUP=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done

[[ -n "$MODE" ]] || { printf '%s\n' 'error: specify --edge or --tunnel so API and Web are rebuilt together' >&2; exit 2; }
[[ "$(id -u)" -eq 0 ]] || { printf '%s\n' 'error: run release.sh as root' >&2; exit 1; }
[[ -f .env && -f .api.env ]] || { printf '%s\n' 'error: missing deploy/vps_docker/.env or .api.env' >&2; exit 1; }
[[ -d data && -d downloads ]] || { printf '%s\n' 'error: missing data/ or downloads/; do not recreate persistent state automatically' >&2; exit 1; }

if [[ -n "$APK" ]]; then
  if [[ "$APK" != /* ]]; then APK="$CALLER_DIR/$APK"; fi
  [[ -f "$APK" ]] || { printf 'error: APK/IPA not found: %s\n' "$APK" >&2; exit 1; }
fi
if [[ -z "$AGE_RECIPIENT" && "$SKIP_BACKUP" -eq 0 ]]; then
  printf '%s\n' 'error: provide --age-recipient age1... for the pre-deploy backup, or explicitly pass --skip-backup' >&2
  exit 1
fi

python3 -B "$ROOT/scripts/project-version.py" check
python3 -B "$ROOT/scripts/check-deploy-config.py" --root "$ROOT"

if [[ -n "$AGE_RECIPIENT" ]]; then
  printf '%s\n' '==> encrypted pre-deploy backup'
  ./backup.sh --age-recipient "$AGE_RECIPIENT"
elif [[ "$SKIP_BACKUP" -eq 1 ]]; then
  printf '%s\n' 'WARN: pre-deploy backup skipped explicitly; ensure an off-host backup exists.' >&2
fi

if [[ -n "$APK" ]]; then
  printf '%s\n' '==> verify and stage mobile artifact'
  STAGE_ARGS=(--root "$ROOT")
  if [[ -n "$DISTRIBUTION" ]]; then STAGE_ARGS+=(--distribution "$DISTRIBUTION"); fi
  python3 -B "$ROOT/scripts/stage-mobile-release.py" "$APK" "${STAGE_ARGS[@]}"
fi

printf '%s\n' "==> deploy ${MODE#--} (build API and Web from the same source)"
if ! ./deploy.sh "$MODE"; then
  printf '%s\n' 'error: deploy.sh failed; its own health-check rollback already ran if a previous image existed.' >&2
  exit 1
fi

if ! ./check.sh "$MODE" || ! python3 -B "$ROOT/scripts/verify-vps-release.py" --root "$ROOT" --mode "${MODE#--}"; then
  printf '%s\n' 'error: post-deploy verification failed; attempting explicit rollback.' >&2
  if ./rollback.sh "$MODE"; then
    printf '%s\n' 'Rollback finished. Inspect logs and the previous image before retrying.' >&2
  else
    printf '%s\n' 'Rollback was unavailable or failed; inspect containers and the previous image manually.' >&2
  fi
  exit 1
fi

printf '%s\n' "Release ${MODE#--} completed and verified."
printf '%s\n' 'Keep the previous image and off-host backup until the release is accepted.'
