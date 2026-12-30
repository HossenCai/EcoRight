#!/usr/bin/env bash
# Generate the Android release keystore for EcoRight.
#
# Usage:
#   scripts/android-init-keystore.sh            # create it (refuses to overwrite)
#   scripts/android-init-keystore.sh --force    # replace an existing keystore
#
# Output (both git-ignored, chmod 600):
#   mobile/ecoright-mobile/.credentials/ecoright-release.keystore
#   mobile/ecoright-mobile/.credentials/keystore.properties
#
# The password is generated here and never printed. Read it with:
#   cat mobile/ecoright-mobile/.credentials/keystore.properties
#
# WARNING: this keystore is the app's identity. If you lose it (or its
# password) after publishing, you cannot ship an update to the same listing
# unless you enrolled in Google Play App Signing. Back up both files offline
# (password manager / encrypted disk), never into git.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="$ROOT/mobile/ecoright-mobile"
CRED_DIR="$APP_DIR/.credentials"
KEYSTORE="$CRED_DIR/ecoright-release.keystore"
PROPS="$CRED_DIR/keystore.properties"

ALIAS="${KEYSTORE_ALIAS:-ecoright}"
DNAME="${KEYSTORE_DNAME:-CN=EcoRight, OU=Mobile, O=EcoRight, L=Singapore, ST=Singapore, C=SG}"
VALIDITY_DAYS="${KEYSTORE_VALIDITY_DAYS:-10000}"

FORCE=0
for arg in "$@"; do
  case "$arg" in
    --force) FORCE=1 ;;
    -h|--help) sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $arg" >&2; exit 1 ;;
  esac
done

# --- locate keytool -------------------------------------------------------
find_keytool() {
  local candidates=()
  [[ -n "${JAVA_HOME:-}" ]] && candidates+=("$JAVA_HOME/bin/keytool")
  # Android Studio's bundled JBR is a full JDK; try it before PATH, because
  # macOS ships /usr/bin/keytool as a stub that fails when no JDK is installed.
  candidates+=("/Applications/Android Studio.app/Contents/jbr/Contents/Home/bin/keytool")
  command -v keytool >/dev/null 2>&1 && candidates+=("$(command -v keytool)")

  local candidate
  for candidate in "${candidates[@]}"; do
    [[ -x "$candidate" ]] || continue
    if "$candidate" -help >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

KEYTOOL="$(find_keytool)" || {
  echo "error: keytool not found. Install a JDK or Android Studio, or set JAVA_HOME." >&2
  exit 1
}

# --- guard ----------------------------------------------------------------
if [[ -e "$KEYSTORE" ]]; then
  if [[ "$FORCE" -ne 1 ]]; then
    cat >&2 <<EOF
error: $KEYSTORE already exists.

Replacing it breaks updates for anyone who installed an APK signed with the
old key. Re-run with --force only if you have not published anything yet.
EOF
    exit 1
  fi
  # keytool opens an existing PKCS12 store before writing to it, so a stale
  # keystore (with the old password) makes generation fail with
  # "keystore password was incorrect". Remove both files first.
  echo "Replacing the existing keystore and properties file."
  rm -f "$KEYSTORE" "$PROPS"
fi

mkdir -p "$CRED_DIR"
chmod 700 "$CRED_DIR"

# --- password -------------------------------------------------------------
gen_password() {
  # 28 chars, alphanumeric only: safe inside keystore.properties and shells.
  # Read a fixed block first — piping straight into `head -c 28` makes tr die
  # of SIGPIPE, and `set -o pipefail` then aborts this script silently with
  # exit 141 before anything is written.
  LC_ALL=C head -c 4096 /dev/urandom | LC_ALL=C tr -dc 'A-Za-z0-9' | LC_ALL=C cut -c1-28
}

PASSWORD="$(gen_password)"
if [[ ${#PASSWORD} -lt 28 ]]; then
  echo "error: could not generate a password" >&2
  exit 1
fi

# --- generate -------------------------------------------------------------
echo "Generating keystore: $KEYSTORE"
if ! "$KEYTOOL" -genkeypair -v \
  -storetype PKCS12 \
  -keystore "$KEYSTORE" \
  -alias "$ALIAS" \
  -keyalg RSA -keysize 2048 \
  -validity "$VALIDITY_DAYS" \
  -storepass "$PASSWORD" \
  -keypass "$PASSWORD" \
  -dname "$DNAME" >/dev/null; then
  echo "error: keytool failed to generate the keystore; nothing was written." >&2
  exit 1
fi

# storeFile is relative to the mobile project root; the Gradle plugin joins it
# with rootProject (android/) — keep this path in sync with that plugin.
cat > "$PROPS" <<EOF
# Android release signing — DO NOT COMMIT. Back this up with the keystore.
storeFile=.credentials/ecoright-release.keystore
storePassword=$PASSWORD
keyAlias=$ALIAS
keyPassword=$PASSWORD
EOF

chmod 600 "$KEYSTORE" "$PROPS"

# --- report ---------------------------------------------------------------
echo
echo "Keystore:   $KEYSTORE"
echo "Properties: $PROPS"
echo
"$KEYTOOL" -list -v -keystore "$KEYSTORE" -storepass "$PASSWORD" \
  | grep -E 'Alias name|Valid from|SHA1:|SHA256:' | sed 's/^[[:space:]]*/  /'
unset PASSWORD
echo
cat <<'EOF'
Next steps:
  1. Back up .credentials/ offline NOW (keystore + properties together).
  2. Build a signed APK:   scripts/android-build.sh --apk
     Build a Play AAB:     scripts/android-build.sh --aab
  3. Keep the SHA-256 fingerprint above — Play Console shows the same value.
EOF
