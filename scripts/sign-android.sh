#!/usr/bin/env bash
# Run in a trusted offline environment, separately from the build.
set -euo pipefail
umask 077
if [[ $# != 8 ]]; then
    echo 'Usage: sign-android.sh APK REBUILD APPROVED_SHA256 KEYSTORE ALIAS PASSWORD_FILE CERT_SHA256 OUTPUT' >&2
    exit 2
fi
tools="${ANDROID_HOME:?}/build-tools/36.0.0"
[[ $3 =~ ^[a-f0-9]{64}$ && $7 =~ ^[a-f0-9]{64}$ && ! -e $8 && ! -L $8 ]]
[[ ! $1 -ef $2 ]]
repo=$(realpath "$(dirname "$0")/..")
for private in "$4" "$6"; do
    [[ -f "$private" && $(realpath "$private") != "$repo/"* ]]
    [[ $(stat -Lc %u "$private") == "$UID" && $(stat -Lc %a "$private") =~ ^[46]00$ ]]
done
stage=$(mktemp -d "$(dirname "$8")/.sign.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
cp -- "$1" "$stage/input.apk"
cmp "$stage/input.apk" "$2"
[[ $(sha256sum < "$stage/input.apk" | cut -d' ' -f1) == "$3" ]] || { echo 'Unapproved APK digest' >&2; exit 1; }
"$tools/zipalign" -c -P 16 4 "$stage/input.apk"
if "$tools/apksigner" verify "$stage/input.apk" >/dev/null 2>&1; then
    echo 'Refusing to re-sign a signed APK' >&2
    exit 1
fi
cert=$(keytool -exportcert -keystore "$4" -alias "$5" -storepass:file "$6" | sha256sum | cut -d' ' -f1)
[[ "$cert" == "$7" ]] || { echo 'Unexpected signing certificate' >&2; exit 1; }
"$tools/apksigner" sign --ks "$4" --ks-key-alias "$5" --ks-pass "file:$6" \
    --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true \
    --v4-signing-enabled false --out "$stage/signed.apk" "$stage/input.apk"
"$tools/apksigner" verify --min-sdk-version 24 --verbose --print-certs "$stage/signed.apk" > "$stage/verified"
grep -Fxq "Signer #1 certificate SHA-256 digest: $7" "$stage/verified"
grep -Fxq 'Number of signers: 1' "$stage/verified"
grep -Eq '^Verified using v3 scheme .*: true$' "$stage/verified"
grep -Eq '^Verified using v2 scheme .*: true$' "$stage/verified"
"$tools/zipalign" -c -P 16 4 "$stage/signed.apk"
ln "$stage/signed.apk" "$8"
cat "$stage/verified"
sha256sum "$8"
