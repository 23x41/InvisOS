#!/usr/bin/env bash
# Regenerate the .i file beside every .iasm file.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --workspace --locked --offline

find kernel drivers userspace tests -name '*.iasm' | sort | while read -r source; do
    target/debug/invis-asm "$source" -o "${source%.iasm}.i"
    echo "assembled: $source"
done
