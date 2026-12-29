#!/usr/bin/env bash
# Build the complete static site in target/web. Nothing here uses the network.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}" CARGO_INCREMENTAL=0
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_PANIC=abort
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/voyager"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
page=crates/web/static/index.html
out=target/web

# The page's policy allows one inline script by its hash. Everything else has to come from a file.
[[ $(grep -oi '<script' "$page" | wc -l) == 1 ]] || { echo "$page must contain exactly one script" >&2; exit 1; }
hash=$(perl -0777 -ne 'print $1 if m{<script type="module">(.*?)</script>}s' "$page" | openssl dgst -sha256 -binary | base64)
grep -Fq "'sha256-$hash'" "$page" || { echo "The policy in $page must allow the loader with 'sha256-$hash'" >&2; exit 1; }

# A different generator could write bindings that don't fit.
locked=$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/"/, "", $3); print $3 }' Cargo.lock)
installed=$(wasm-bindgen --version | cut -d' ' -f2) || installed=none
if [[ "$installed" != "$locked" ]]; then
    echo "Found wasm-bindgen $installed. Run: cargo install wasm-bindgen-cli --version $locked --locked" >&2
    exit 1
fi

cargo build --frozen --release -p voyager-web --target wasm32-unknown-unknown
rm -rf -- "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
    --out-dir "$out" --out-name voyager "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/voyager_web.wasm"
cp -R crates/web/static/. "$out/"
find "$out" -type d -exec chmod 755 {} + -o -type f -exec chmod 644 {} +
(cd "$out" && find . -type f | LC_ALL=C sort | xargs wc -c)
