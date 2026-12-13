#!/usr/bin/env bash
# Regenerate the .invis file beside every .iasm file.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --workspace --locked --offline

find kernel drivers userspace tests -name '*.iasm' | sort | while read -r source; do
    target/debug/invis-asm "$source" -o "${source%.iasm}.invis"
    echo "assembled: $source"
done
