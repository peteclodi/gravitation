#!/usr/bin/env bash
set -euo pipefail

# Generate a persistent RSA-2048 release keystore for sideloaded Android / Fire HD 10
# APK signing so future builds upgrade cleanly in place without uninstalling.
#
# Usage:
#   ./scripts/generate-android-keystore.sh [output-path]
#
# Outputs ONLY instructions — never prints secret values to logs or commits files.

OUT_PATH="${1:-$HOME/.android/gravitation-release.jks}"
ALIAS="${GRAVITATION_KEY_ALIAS:-gravitation}"

if ! command -v keytool >/dev/null 2>&1; then
  echo "Error: 'keytool' not found. Install a JDK (e.g., OpenJDK 17 or 21)." >&2
  exit 1
fi

mkdir -p "$(dirname "$OUT_PATH")"

if [ -f "$OUT_PATH" ]; then
  echo "Keystore already exists at: $OUT_PATH" >&2
  echo "Delete or choose a different output path to avoid overwriting your signing key!" >&2
  exit 1
fi

keytool -genkeypair \
  -v \
  -keystore "$OUT_PATH" \
  -keyalg RSA \
  -keysize 2048 \
  -validity 10000 \
  -alias "$ALIAS" \
  -dname "CN=Gravitation App, O=Pete Clodi, C=US"

chmod 600 "$OUT_PATH"

cat <<EOF

Created persistent Android release keystore:
  $OUT_PATH (alias: $ALIAS, validity: 10,000 days)

Back up this file securely! Losing it means users must uninstall/reinstall once to switch keys.

Next, upload these 4 GitHub Actions secrets to peteclodi/gravitation:
  1. ANDROID_KEYSTORE_BASE64:
       base64 -w 0 "$OUT_PATH" | gh secret set ANDROID_KEYSTORE_BASE64 --repo peteclodi/gravitation
  2. ANDROID_KEYSTORE_PASSWORD:
       gh secret set ANDROID_KEYSTORE_PASSWORD --repo peteclodi/gravitation
  3. ANDROID_KEY_ALIAS:
       printf '%s' "$ALIAS" | gh secret set ANDROID_KEY_ALIAS --repo peteclodi/gravitation
  4. ANDROID_KEY_PASSWORD:
       gh secret set ANDROID_KEY_PASSWORD --repo peteclodi/gravitation
EOF
