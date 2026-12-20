#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG="${1:-}"
if [[ ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Usage: $0 vMAJOR.MINOR.PATCH" >&2
    exit 2
fi

cd "$ROOT"
if ! git diff --quiet || ! git diff --cached --quiet; then
    echo "Commit all source changes before publishing a release." >&2
    exit 1
fi
command -v gh >/dev/null || { echo "GitHub CLI (gh) is required" >&2; exit 1; }
gh auth status >/dev/null

scripts/build-wasm.sh

HEAD="$(git rev-parse HEAD)"
if git show-ref --tags --verify --quiet "refs/tags/$TAG"; then
    TAG_HEAD="$(git rev-list -n 1 "$TAG")"
    if [[ "$TAG_HEAD" != "$HEAD" ]]; then
        echo "$TAG already exists and does not point at HEAD" >&2
        exit 1
    fi
else
    git tag -a "$TAG" -m "Qouter Rust $TAG" "$HEAD"
fi

git push origin HEAD
git push origin "$TAG"

if gh release view "$TAG" >/dev/null 2>&1; then
    gh release upload "$TAG" dist/qouter-rust.wasm --clobber
else
    gh release create "$TAG" dist/qouter-rust.wasm \
        --verify-tag \
        --title "Qouter Rust $TAG" \
        --generate-notes
fi

echo "Published https://github.com/TheGloved1/Qouter/releases/tag/$TAG"
