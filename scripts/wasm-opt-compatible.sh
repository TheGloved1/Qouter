#!/usr/bin/env bash
set -euo pipefail

wasm_opt="${REAL_WASM_OPT:-wasm-opt}"
filtered=()
for argument in "$@"; do
    if [[ "$argument" != "--enable-bulk-memory-opt" ]]; then
        filtered+=("$argument")
    fi
done

exec "$wasm_opt" "${filtered[@]}"
