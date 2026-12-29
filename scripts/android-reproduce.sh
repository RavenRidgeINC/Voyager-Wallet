#!/usr/bin/env bash
# Build the committed tree twice. Never read a keystore or publish a binary.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${GRADLE:?Source scripts/android-tools.sh first}"
tools="${ANDROID_HOME:?}/build-tools/36.0.0"
export TZ=UTC LC_ALL=C.UTF-8
revision=$(git rev-parse --verify 'HEAD^{commit}')
export SOURCE_DATE_EPOCH
SOURCE_DATE_EPOCH=$(git show -s --format=%ct "$revision")
[[ $(rustc --version) == 'rustc 1.101.0 '* ]]
out="$PWD/target/android-evidence/$revision"
mkdir -p "$out"
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
git archive --format=tar "$revision" > "$work/source.tar"
build() (
    dir="$work/$1"
    mkdir "$dir"
    tar -xf "$work/source.tar" -C "$dir"
    cd "$dir"
    shift
    "$GRADLE" -p android --no-daemon --no-build-cache --dependency-verification strict \
        --console plain "$@" :app:assembleRelease
    apk=android/app/build/outputs/apk/release/app-release-unsigned.apk
    "$tools/zipalign" -c -P 16 4 "$apk"
    "$tools/aapt" dump permissions "$apk" > "$dir/permissions.txt"
    grep -Fxq 'package: com.ravenridge.voyager.preview' "$dir/permissions.txt"
    if grep '^uses-permission' "$dir/permissions.txt" | grep -Fvx "uses-permission: name='com.ravenridge.voyager.preview.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'"; then
        echo 'Unexpected runtime permission' >&2
        exit 1
    fi
    unzip -Z1 "$apk" | grep -E '^lib/.+[.]so$' > "$dir/libraries"
    for abi in arm64-v8a x86_64; do
        grep -Fxq "lib/$abi/libvoyager_android.so" "$dir/libraries"
    done
    while IFS= read -r lib; do
        unzip -p "$apk" "$lib" > "$dir/lib.so"
        readelf -lW "$dir/lib.so" | awk '/^  LOAD / { print $NF }' > "$dir/align"
        test -s "$dir/align"
        if grep -Evx '0x(4000|8000|10000)' "$dir/align"; then
            echo "Unexpected ELF alignment in $lib" >&2
            exit 1
        fi
    done < "$dir/libraries"
    cp "$apk" "$dir/unsigned.apk"
)
build first
build second-clean-room --offline
cmp "$work/first/unsigned.apk" "$work/second-clean-room/unsigned.apk"
cp "$work/first/unsigned.apk" "$out/unsigned.apk"
cp "$work/second-clean-room/unsigned.apk" "$out/rebuilt.apk"
cd "$out"
sha256sum unsigned.apk rebuilt.apk | tee SHA256SUMS
printf 'Verified identical unsigned APKs for %s in %s\n' "$revision" "$out"
