#!/usr/bin/env bash
# The browser code only exists for wasm32, so the Linux checks never see it.
set -euo pipefail
cd "$(dirname "$0")/.."
export CLIPPY_CONF_DIR="$PWD/scripts/sast"
target=wasm32-unknown-unknown
# Check the resolved WASM graph, including indirect dependencies.
graph=$(cargo tree --frozen --target "$target" -p voyager-web --edges normal --prefix none)
if grep -Eq "^(voyager-(review|desktop|android-jni|signer|seed)|bip39) " <<<"$graph"; then
    echo "Native wallet dependency linked to watch-only web app" >&2
    exit 1
fi
# Without its policy Clippy would pass everything. This has to fail for this target, as in sast-rust.sh.
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
echo 'use std::env::vars_os as settings; fn main() { let _ = settings(); }' > "$work/fixture.rs"
if clippy-driver --edition 2024 --target "$target" --emit metadata --out-dir "$work" \
        -F clippy::disallowed_methods "$work/fixture.rs" 2>"$work/diagnostic"; then
    echo 'Clippy did not enforce the production API policy.' >&2
    exit 1
fi
grep -Fq 'std::env::vars_os' "$work/diagnostic"
grep -Fq 'disallowed' "$work/diagnostic"

cargo clippy --frozen -p voyager-web --lib --no-deps --target "$target" -- \
    -D warnings -F clippy::disallowed_methods -F clippy::dbg_macro \
    -F clippy::unwrap_used -F clippy::expect_used -F clippy::panic \
    -F clippy::mem_forget -F clippy::undocumented_unsafe_blocks
