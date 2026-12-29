#!/usr/bin/env bash
# Check production targets only. Test fixtures use loopback listeners and unwrap.
set -euo pipefail
cd "$(dirname "$0")/.."
export CLIPPY_CONF_DIR="$PWD/scripts/sast"
# A compiled, never executed fixture checks that Clippy loaded this policy.
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
echo 'use std::env::vars_os as settings; fn main() { let _ = settings(); }' > "$work/fixture.rs"
if clippy-driver --edition 2024 --emit metadata --out-dir "$work" -F clippy::disallowed_methods \
        "$work/fixture.rs" 2>"$work/diagnostic"; then
    echo 'Clippy did not enforce the production API policy.' >&2
    exit 1
fi
grep -Fq 'std::env::vars_os' "$work/diagnostic"
grep -Fq 'disallowed' "$work/diagnostic"

cargo clippy --frozen --workspace --lib --bins --no-deps -- \
    -D warnings -F clippy::disallowed_methods -F clippy::dbg_macro \
    -F clippy::unwrap_used -F clippy::expect_used -F clippy::panic \
    -F clippy::mem_forget -F clippy::undocumented_unsafe_blocks
