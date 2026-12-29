#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bin="${ANDROID_HOME:?}/ndk/27.1.12297006/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android28-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$bin/x86_64-linux-android28-clang"
export CARGO_TARGET_DIR="$PWD/android/app/build/rust" CARGO_INCREMENTAL=0
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/voyager"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
export CARGO_ENCODED_RUSTFLAGS+=$'\x1f-Clink-arg=-Wl,-z,max-page-size=16384\x1f-Clink-arg=-Wl,--build-id=none\x1f-Cstrip=symbols'
build_abi() {
    cargo build --frozen --release -p voyager-android-jni --target "$1"
    install -Dm644 "$CARGO_TARGET_DIR/$1/release/libvoyager_android.so" \
        "android/app/build/generated/voyager/jniLibs/$2/libvoyager_android.so"
}
build_abi aarch64-linux-android arm64-v8a
build_abi x86_64-linux-android x86_64
