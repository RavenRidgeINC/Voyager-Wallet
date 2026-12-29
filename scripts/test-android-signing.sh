#!/usr/bin/env bash
# Disposable test identity only. Never supply release credentials to this job.
set -euo pipefail
umask 077
[[ $# == 3 ]] || { echo 'Usage: test-android-signing.sh APK REBUILD OUTPUT' >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
key="$work/test.p12"
password="$work/password"
openssl rand -hex 32 > "$password"
keytool -genkeypair -alias preview -keyalg RSA -keysize 4096 -sigalg SHA256withRSA \
    -keystore "$key" -storetype PKCS12 -storepass:file "$password" -keypass:file "$password" \
    -validity 30 -dname 'CN=Voyager disposable test only'
cert=$(keytool -exportcert -keystore "$key" -alias preview -storepass:file "$password" | sha256sum | cut -d' ' -f1)
digest=$(sha256sum < "$1" | cut -d' ' -f1)
sign() {
    "$(dirname "$0")/sign-android.sh" "$1" "$2" "$3" "$key" preview "$password" "$4" "$5"
}
wrong=$(printf '%064d' 0)
if sign "$1" "$2" "$wrong" "$cert" "$work/bad.apk"; then exit 1; fi
if sign "$1" "$2" "$digest" "$wrong" "$work/bad.apk"; then exit 1; fi
printf 'different' > "$work/other.apk"
if sign "$1" "$work/other.apk" "$digest" "$cert" "$work/bad.apk"; then exit 1; fi
test ! -e "$work/bad.apk"
sign "$1" "$2" "$digest" "$cert" "$3"
cp "$3" "$work/modified.apk"
printf 'changed' | dd of="$work/modified.apk" bs=1 seek=512 conv=notrunc status=none
if "$ANDROID_HOME/build-tools/36.0.0/apksigner" verify "$work/modified.apk" >/dev/null 2>&1; then
    echo 'Verification accepted a modified APK' >&2
    exit 1
fi
echo 'Signing and negative verification tests passed.'
