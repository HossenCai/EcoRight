#!/usr/bin/env bash
# Build a signed Android artifact for EcoRight.
#
# Usage:
#   scripts/android-build.sh                     # signed release APK
#   scripts/android-build.sh --aab               # signed release AAB (Play Store)
#   scripts/android-build.sh --apk --aab         # both
#   python3 scripts/project-version.py set 0.2.0 --android-code 6
#   scripts/android-build.sh --aab              # after explicit version sync
#   scripts/android-build.sh --api-base https://app.ecoright.net
#   scripts/android-build.sh --allow-cleartext --api-base http://192.168.1.100:3006
#   scripts/android-build.sh --apk --install     # build, then adb install -r
#   scripts/android-build.sh --debug             # unsigned debug APK (needs Metro)
#
# Options:
#   --apk | --aab        artifact type(s); default --apk
#   --bump <part>        rejected: use project-version.py set VERSION
#                        --android-code N to synchronize all platforms explicitly
#   --api-base <url>     value for EXPO_PUBLIC_API_BASE (baked into the bundle).
#                        Defaults to $EXPO_PUBLIC_API_BASE or mobile/.env
#   EXPO_PUBLIC_PRIVACY_URL (environment only) overrides the in-app privacy
#                        policy link; defaults to <api-base>/privacy.
#   --allow-cleartext    permit plain HTTP at runtime (LAN testing only — never
#                        ship this; production must be HTTPS)
#   --install            install on the connected device: `adb install -r` for an
#                        APK; for an AAB, split + install via bundletool
#   --install-only [f]   skip the build and install an existing artifact
#                        (default: the newest .apk/.aab in the output dir)
#   --no-prebuild        reuse the existing android/ directory
#   --debug              build the debug variant instead of release
#   --out <dir>          output directory (default: mobile/ecoright-mobile/builds)
#   -h | --help
#
# Environment:
#   BUNDLETOOL_JAR       path to bundletool-all-*.jar (default: newest in
#                        ~/.bundletool). Needed to inspect/build or install AABs.
#
# Release builds require mobile/ecoright-mobile/.credentials/keystore.properties
# (create it once with scripts/android-init-keystore.sh). The script fails
# rather than silently signing with the debug key.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="$ROOT/mobile/ecoright-mobile"
ANDROID_DIR="$APP_DIR/android"
CRED_PROPS="$APP_DIR/.credentials/keystore.properties"
OUT_DIR="$APP_DIR/builds"

BUILD_APK=0
BUILD_AAB=0
BUMP=""
API_BASE="${EXPO_PUBLIC_API_BASE:-}"
PRIVACY_URL="${EXPO_PUBLIC_PRIVACY_URL:-}"
ALLOW_CLEARTEXT=0
DO_INSTALL=0
NO_PREBUILD=0
VARIANT="release"
INSTALL_ONLY=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --apk) BUILD_APK=1 ;;
    --aab) BUILD_AAB=1 ;;
    --bump) BUMP="${2:-}"; shift ;;
    --api-base) API_BASE="${2:-}"; shift ;;
    --allow-cleartext) ALLOW_CLEARTEXT=1 ;;
    --install) DO_INSTALL=1 ;;
    --install-only)
      DO_INSTALL=1
      # Optional path; empty means "the newest artifact in the output dir".
      if [[ -n "${2:-}" && "${2:-}" != -* ]]; then INSTALL_ONLY="$2"; shift; else INSTALL_ONLY=auto; fi
      ;;
    --no-prebuild) NO_PREBUILD=1 ;;
    --debug) VARIANT="debug" ;;
    --out) OUT_DIR="${2:-}"; shift ;;
    -h|--help) sed -n '2,39p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 1 ;;
  esac
  shift
done

[[ "$BUILD_APK" -eq 0 && "$BUILD_AAB" -eq 0 ]] && BUILD_APK=1

if [[ -n "$BUMP" ]]; then
  echo "error: local --bump is disabled; explicitly synchronize every platform first:" >&2
  echo "  python3 scripts/project-version.py set X.Y.Z --android-code N" >&2
  exit 1
fi

if [[ -z "$INSTALL_ONLY" ]]; then
  python3 -B "$ROOT/scripts/project-version.py" check
  if [[ "$NO_PREBUILD" -eq 1 ]]; then
    python3 -B "$ROOT/scripts/project-version.py" check --android-native
  fi
fi

# --- toolchain ------------------------------------------------------------
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
if [[ ! -x "$JAVA_HOME/bin/java" ]]; then
  echo "error: JAVA_HOME=$JAVA_HOME has no bin/java. Install a JDK 17+ or set JAVA_HOME." >&2
  exit 1
fi
if [[ ! -d "$ANDROID_HOME" ]]; then
  echo "error: ANDROID_HOME=$ANDROID_HOME does not exist. Install the Android SDK or set ANDROID_HOME." >&2
  exit 1
fi
export PATH="$ANDROID_HOME/platform-tools:$PATH"

# An AAB is a Play upload format, not something `adb install` accepts. To try
# one on a device, bundletool splits it for that device and installs the
# resulting APKs (they are re-signed with the same release key).
install_aab() {
  local aab="$1"
  local jar="${BUNDLETOOL_JAR:-}"
  if [[ -z "$jar" ]]; then
    jar="$(ls "$HOME"/.bundletool/bundletool-all-*.jar 2>/dev/null | sort -V | tail -1 || true)"
  fi
  if [[ -z "$jar" || ! -f "$jar" ]]; then
    cat >&2 <<EOF
error: bundletool not found. An AAB cannot be installed directly — it must be
       split for the device first.

  mkdir -p "\$HOME/.bundletool"
  curl -L -o "\$HOME/.bundletool/bundletool-all-1.18.3.jar" \\
    https://github.com/google/bundletool/releases/download/1.18.3/bundletool-all-1.18.3.jar

Then re-run, or set BUNDLETOOL_JAR=/path/to/bundletool-all.jar.
EOF
    exit 1
  fi

  local store_file alias_name pwfile apks
  store_file="$APP_DIR/$(sed -n 's/^storeFile=//p' "$CRED_PROPS")"
  alias_name="$(sed -n 's/^keyAlias=//p' "$CRED_PROPS")"

  # bundletool re-signs the split APKs, so it needs the password too. Pass it
  # through a 600 temp file rather than argv (which is world-readable in `ps`).
  pwfile="$(mktemp)"
  chmod 600 "$pwfile"
  sed -n 's/^storePassword=//p' "$CRED_PROPS" > "$pwfile"
  apks="$(mktemp -u).apks"
  # Expand the paths now: a function referencing `local` vars from an EXIT trap
  # would hit "unbound variable" under `set -u` once the function has returned.
  trap "rm -f '$pwfile' '$apks'" EXIT

  echo "==> bundletool build-apks ($(basename "$jar"))"
  "$JAVA_HOME/bin/java" -jar "$jar" build-apks \
    --bundle="$aab" \
    --output="$apks" \
    --ks="$store_file" \
    --ks-pass="file:$pwfile" \
    --key-pass="file:$pwfile" \
    --ks-key-alias="$alias_name" \
    --connected-device

  echo "==> bundletool install-apks"
  # Some OEM ROMs (MIUI/HarmonyOS-style install confirmations) reject the
  # ddmlib install session with INSTALL_FAILED_ABORTED, while adb's own
  # install-multiple works. Fall back to extracting the splits and using adb.
  if ! "$JAVA_HOME/bin/java" -jar "$jar" install-apks --apks="$apks"; then
    echo "==> bundletool install failed; retrying with adb install-multiple"
    local splitdir
    splitdir="$(mktemp -d)"
    trap "rm -rf '$splitdir'; rm -f '$pwfile' '$apks'" EXIT
    unzip -q "$apks" -d "$splitdir"
    # shellcheck disable=SC2046
    adb install-multiple -r $(find "$splitdir" -name '*.apk' | sort)
  fi
}

# --- install-only short circuit -------------------------------------------
# Runs before build prerequisites: nothing is built, so no API base is needed.
# Version changes are always explicit and never performed by this script.
if [[ -n "$INSTALL_ONLY" ]]; then
  ARTIFACTS=()
  if [[ "$INSTALL_ONLY" == "auto" ]]; then
    newest="$(ls -t "$OUT_DIR"/*.apk "$OUT_DIR"/*.aab 2>/dev/null | head -1 || true)"
    [[ -n "$newest" ]] || { echo "error: no artifact in $OUT_DIR; build one first." >&2; exit 1; }
    ARTIFACTS+=("$newest")
  else
    [[ -f "$INSTALL_ONLY" ]] || { echo "error: $INSTALL_ONLY does not exist" >&2; exit 1; }
    ARTIFACTS+=("$INSTALL_ONLY")
  fi
  echo "==> installing ${ARTIFACTS[0]}"
  adb get-state >/dev/null 2>&1 || { echo "error: no device/emulator in adb" >&2; exit 1; }
  case "${ARTIFACTS[0]}" in
    *.aab) install_aab "${ARTIFACTS[0]}" ;;
    *)     adb install -r "${ARTIFACTS[0]}" ;;
  esac
  exit 0
fi

# --- release prerequisites ------------------------------------------------
if [[ "$VARIANT" == "release" ]]; then
  if [[ ! -f "$CRED_PROPS" ]]; then
    cat >&2 <<EOF
error: missing $CRED_PROPS

A release build must be signed with the project keystore. Create it once:
  scripts/android-init-keystore.sh
EOF
    exit 1
  fi
  if [[ -z "$API_BASE" && -f "$APP_DIR/.env" ]]; then
    API_BASE="$(sed -n 's/^EXPO_PUBLIC_API_BASE=//p' "$APP_DIR/.env" | tail -1)"
  fi
  if [[ -z "$API_BASE" ]]; then
    echo "error: no API base. Pass --api-base https://… or set EXPO_PUBLIC_API_BASE." >&2
    echo "       Release builds bake the URL in; the app has no server field." >&2
    exit 1
  fi
  if [[ "$API_BASE" == http://* && "$ALLOW_CLEARTEXT" -eq 0 ]]; then
    echo "error: $API_BASE is plain HTTP and Android blocks cleartext in release." >&2
    echo "       Use HTTPS for a shippable build, or --allow-cleartext for LAN testing." >&2
    exit 1
  fi
fi

# The privacy policy is served by the same backend at /privacy, so the in-app
# link defaults to it. Override with EXPO_PUBLIC_PRIVACY_URL when the policy
# lives elsewhere.
if [[ -z "$PRIVACY_URL" && -n "$API_BASE" ]]; then
  PRIVACY_URL="${API_BASE%/}/privacy"
fi

# --- prebuild -------------------------------------------------------------
if [[ "$NO_PREBUILD" -eq 0 ]]; then
  echo "==> expo prebuild --platform android"
  ( cd "$APP_DIR" && ./node_modules/.bin/expo prebuild --platform android --no-install )
fi
[[ -d "$ANDROID_DIR" ]] || { echo "error: $ANDROID_DIR missing; run without --no-prebuild" >&2; exit 1; }
python3 -B "$ROOT/scripts/project-version.py" check --android-native

# Prebuild may reuse stale branding; --no-prebuild must also refresh it. Touch
# only the branding resources, keeping all other native customizations intact.
node "$ROOT/scripts/sync-mobile-branding.cjs"

# --- cleartext manifest (local testing only) ------------------------------
CLEARTEXT_MANIFEST="$ANDROID_DIR/app/src/release/AndroidManifest.xml"
if [[ "$ALLOW_CLEARTEXT" -eq 1 ]]; then
  mkdir -p "$(dirname "$CLEARTEXT_MANIFEST")"
  cat > "$CLEARTEXT_MANIFEST" <<'XML'
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools">
    <!-- LOCAL TESTING ONLY. Generated by scripts/android-build.sh with the
         allow-cleartext flag. Never ship this file: production builds must
         use HTTPS. (Note: an XML comment cannot contain a double hyphen, so
         the flag is spelled out rather than quoted.) -->
    <application android:usesCleartextTraffic="true" tools:targetApi="28" tools:replace="android:usesCleartextTraffic" />
</manifest>
XML
  echo "==> cleartext HTTP allowed (release manifest override written)"
else
  rm -f "$CLEARTEXT_MANIFEST"
fi

# --- build ----------------------------------------------------------------
TASKS=()
TASK_VARIANT="Release"
[[ "$VARIANT" != debug ]] || TASK_VARIANT="Debug"
[[ "$BUILD_APK" -eq 1 ]] && TASKS+=("assemble$TASK_VARIANT")
[[ "$BUILD_AAB" -eq 1 ]] && TASKS+=("bundle$TASK_VARIANT")

# Gradle does not treat EXPO_PUBLIC_API_BASE as a task input, so switching
# --api-base between runs would silently reuse the previous JS bundle (an AAB
# built for production kept the staging URL this way). Dropping the generated
# bundle forces the embed task to re-run with the current value.
rm -rf "$ANDROID_DIR/app/build/generated/assets/react/$VARIANT"

echo "==> gradle ${TASKS[*]}  (EXPO_PUBLIC_API_BASE=$API_BASE)"
( cd "$ANDROID_DIR" \
  && EXPO_PUBLIC_API_BASE="$API_BASE" EXPO_PUBLIC_PRIVACY_URL="$PRIVACY_URL" ./gradlew "${TASKS[@]}" )

# --- collect --------------------------------------------------------------
mkdir -p "$OUT_DIR"
VERSION="$(python3 -B "$ROOT/scripts/project-version.py" get)"
VERSION_CODE="$(python3 -B "$ROOT/scripts/project-version.py" get --field android-code)"
STAMP="$(date +%Y%m%d-%H%M%S)"

shopt -s nullglob
ARTIFACTS=()
if [[ "$BUILD_APK" -eq 1 ]]; then
  for f in "$ANDROID_DIR"/app/build/outputs/apk/"$VARIANT"/*.apk; do
    python3 -B "$ROOT/scripts/check-mobile-artifact.py" "$f" --expected-version "$VERSION" --expected-build "$VERSION_CODE"
    dest="$OUT_DIR/ecoright-${VERSION}-${VERSION_CODE}-${VARIANT}-${STAMP}-$(basename "$f")"
    cp "$f" "$dest"
    python3 -B "$ROOT/scripts/check-mobile-artifact.py" "$dest" --write-sidecars
    ARTIFACTS+=("$dest")
  done
fi
if [[ "$BUILD_AAB" -eq 1 ]]; then
  for f in "$ANDROID_DIR"/app/build/outputs/bundle/"$VARIANT"/*.aab; do
    python3 -B "$ROOT/scripts/check-mobile-artifact.py" "$f" --expected-version "$VERSION" --expected-build "$VERSION_CODE"
    dest="$OUT_DIR/ecoright-${VERSION}-${VERSION_CODE}-${VARIANT}-${STAMP}-$(basename "$f")"
    cp "$f" "$dest"
    python3 -B "$ROOT/scripts/check-mobile-artifact.py" "$dest" --write-sidecars
    ARTIFACTS+=("$dest")
  done
fi
shopt -u nullglob

[[ ${#ARTIFACTS[@]} -gt 0 ]] || { echo "error: no artifacts found under android/app/build/outputs" >&2; exit 1; }

# --- verify signature -----------------------------------------------------
APKSIGNER="$(ls -d "$ANDROID_HOME"/build-tools/*/apksigner 2>/dev/null | sort -V | tail -1 || true)"
JARSIGNER="$JAVA_HOME/bin/jarsigner"
for f in "${ARTIFACTS[@]}"; do
  echo
  echo "==> $f  ($(du -h "$f" | cut -f1))"
  if [[ "$VARIANT" == "release" ]]; then
    case "$f" in
      *.apk)
        if [[ -n "$APKSIGNER" ]]; then
          "$APKSIGNER" verify --print-certs "$f" | sed 's/^/    /'
        else
          echo "error: apksigner missing; cannot verify release APK signature" >&2
          exit 1
        fi
        # NB: capture the listing first — `unzip -l | grep -q` would make grep
        # exit early, SIGPIPE unzip, and `set -o pipefail` would report a false
        # failure.
        APK_LISTING="$(unzip -l "$f" 2>/dev/null || true)"
        if [[ "$APK_LISTING" == *assets/index.android.bundle* ]]; then
          echo "    JS bundle embedded: yes (runs without Metro)"
        else
          echo "error: release APK has no embedded JavaScript bundle; refusing to approve a Metro-dependent download" >&2
          exit 1
        fi
        ;;
      *.aab)
        # apksigner only understands APKs; an AAB is a signed JAR.
        if [[ -x "$JARSIGNER" ]]; then
          JAR_OUT="$("$JARSIGNER" -verify "$f" 2>&1)"
          if [[ "$JAR_OUT" == *"jar verified"* ]]; then
            echo "    jar signature verified (not a Play Console acceptance check)"
            echo "$JAR_OUT" | grep -E "^Signer|CN=" | head -3 | sed 's/^/    /' || true
          else
            echo "error: jarsigner did not verify the AAB signature" >&2
            exit 1
          fi
        else
          echo "error: jarsigner missing; cannot verify release AAB signature" >&2
          exit 1
        fi
        ;;
    esac
  fi
done

# --- install --------------------------------------------------------------
if [[ "$DO_INSTALL" -eq 1 ]]; then
  adb get-state >/dev/null 2>&1 || { echo "error: no device/emulator in adb" >&2; exit 1; }
  case "${ARTIFACTS[0]}" in
    *.aab) install_aab "${ARTIFACTS[0]}" ;;
    *)     adb install -r "${ARTIFACTS[0]}" ;;
  esac
fi

echo
echo "Done. Artifacts in $OUT_DIR"
