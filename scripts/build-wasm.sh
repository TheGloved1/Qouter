#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SUNBIRD_REF="${SUNBIRD_REF:-d08d6cd7451eef0c90f2cf50b74970252a40763d}"
CACHE_ROOT="${SUNBIRD_BUILD_DIR:-$ROOT/.sunbird-build}"
SUNBIRD_SOURCE="$CACHE_ROOT/sunbird-source"
SUNBIRD_WORKSPACE="$CACHE_ROOT/sunbird-workspace"
OUTPUT_DIR="${QOUTER_WASM_DIR:-$ROOT/dist}"

command -v git >/dev/null || { echo "git is required" >&2; exit 1; }
command -v cargo >/dev/null || { echo "cargo is required" >&2; exit 1; }
command -v rustc >/dev/null || { echo "rustc is required" >&2; exit 1; }
WASM_OPT_BIN="${WASM_OPT_BIN:-$(command -v wasm-opt || true)}"
if [[ -z "$WASM_OPT_BIN" ]]; then
    echo "wasm-opt is required; install Binaryen or set WASM_OPT_BIN" >&2
    exit 1
fi

mkdir -p "$CACHE_ROOT" "$OUTPUT_DIR"

if [[ ! -d "$SUNBIRD_SOURCE/.git" ]]; then
    git clone --filter=blob:none https://github.com/sunbird-tools/sunbird.git "$SUNBIRD_SOURCE"
fi
git -C "$SUNBIRD_SOURCE" fetch --quiet origin "$SUNBIRD_REF"
git -C "$SUNBIRD_SOURCE" checkout --quiet --force "$SUNBIRD_REF"

if command -v rustup >/dev/null; then
    rustup toolchain install nightly-2026-11-20 \
        --profile minimal \
        --component rust-src \
        --target wasm32-unknown-unknown
else
    echo "rustup not found; using the installed Rust toolchain"
fi

rm -rf "$SUNBIRD_WORKSPACE"
mkdir -p "$SUNBIRD_WORKSPACE"
rsync -a --exclude='.git' "$SUNBIRD_SOURCE/" "$SUNBIRD_WORKSPACE/"
mkdir -p "$SUNBIRD_WORKSPACE/plugins/qouter-rust"
rsync -a \
    --exclude='.git' \
    --exclude='target' \
    --exclude='packed' \
    --exclude='dist' \
    --exclude='.sunbird-build' \
    --exclude='.github' \
    "$ROOT/" "$SUNBIRD_WORKSPACE/plugins/qouter-rust/"

if ! grep -q '"qouter-rust",' "$SUNBIRD_WORKSPACE/plugins/Cargo.toml"; then
    sed -i '/"quick-mention",/i\  "qouter-rust",' "$SUNBIRD_WORKSPACE/plugins/Cargo.toml"
fi
if [[ -f "$SUNBIRD_WORKSPACE/plugins/.cargo/config.toml" ]]; then
    mv "$SUNBIRD_WORKSPACE/plugins/.cargo/config.toml" \
        "$CACHE_ROOT/sunbird-plugin-config.toml"
fi

WASM_OPT="$ROOT/scripts/wasm-opt-compatible.sh" \
REAL_WASM_OPT="$WASM_OPT_BIN" \
CARGO_TARGET_DIR="$CACHE_ROOT/target" \
    cargo run --quiet --release \
        --manifest-path "$SUNBIRD_WORKSPACE/Cargo.toml" \
        -p plugin-pack -- \
        "$SUNBIRD_WORKSPACE/plugins/qouter-rust" \
        --out "$OUTPUT_DIR"

test -s "$OUTPUT_DIR/qouter-rust.wasm"
file "$OUTPUT_DIR/qouter-rust.wasm"
echo "Built $OUTPUT_DIR/qouter-rust.wasm"
