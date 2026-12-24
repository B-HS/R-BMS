#!/usr/bin/env bash
# Puts the Developer ID certificate of MACOS_CERTIFICATE_P12 (base64 of a .p12) into a temporary
# keychain and writes the identity it holds to GITHUB_ENV as SIGNING_IDENTITY, unless
# APPLE_SIGNING_IDENTITY names one. The release workflow runs it twice: once on its own, beside the
# builds, so that a wrong secret shows in the first seconds, and once where the app is signed.
# Only the shape of a bad value is reported, never the value.
# Environment: MACOS_CERTIFICATE_P12, MACOS_CERTIFICATE_PASSWORD, APPLE_SIGNING_IDENTITY (optional),
# RUNNER_TEMP, GITHUB_ENV.
set -euo pipefail
export LC_ALL=C
KEYCHAIN="$RUNNER_TEMP/rbms-signing.keychain-db"
KEYCHAIN_PASSWORD="$(openssl rand -base64 24)"
# tolerate wrapped or pasted base64 (newlines, CR, spaces)
printf '%s' "$MACOS_CERTIFICATE_P12" | tr -d ' \t\r\n' > "$RUNNER_TEMP/certificate.b64"
OUTSIDE="$(tr -d 'A-Za-z0-9+/=' < "$RUNNER_TEMP/certificate.b64" | wc -c | tr -d ' ')"
if [ "$OUTSIDE" != "0" ] || ! base64 --decode < "$RUNNER_TEMP/certificate.b64" > "$RUNNER_TEMP/certificate.p12"; then
  rm -f "$RUNNER_TEMP/certificate.b64" "$RUNNER_TEMP/certificate.p12"
  echo "MACOS_CERTIFICATE_P12 is not the base64 text of a .p12 file ($OUTSIDE bytes outside the base64 alphabet)." >&2
  echo "Set it with: base64 -i certificate.p12 | gh secret set MACOS_CERTIFICATE_P12" >&2
  exit 1
fi
rm -f "$RUNNER_TEMP/certificate.b64"
security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
security set-keychain-settings -lut 21600 "$KEYCHAIN"
security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
if ! security import "$RUNNER_TEMP/certificate.p12" -P "$MACOS_CERTIFICATE_PASSWORD" -A -t cert -f pkcs12 -k "$KEYCHAIN" > /dev/null; then
  rm -f "$RUNNER_TEMP/certificate.p12"
  echo "The certificate did not open with MACOS_CERTIFICATE_PASSWORD." >&2
  exit 1
fi
rm -f "$RUNNER_TEMP/certificate.p12"
security set-key-partition-list -S apple-tool:,apple: -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN" > /dev/null
security list-keychain -d user -s "$KEYCHAIN"
IDENTITY="$APPLE_SIGNING_IDENTITY"
if [ -z "$IDENTITY" ]; then
  IDENTITY="$(security find-identity -v -p codesigning "$KEYCHAIN" | sed -n 's/.*"\(.*\)".*/\1/p' | head -1)"
fi
if [ -z "$IDENTITY" ]; then
  echo "failed to derive a signing identity from MACOS_CERTIFICATE_P12" >&2
  exit 1
fi
echo "SIGNING_IDENTITY=$IDENTITY" >> "$GITHUB_ENV"
