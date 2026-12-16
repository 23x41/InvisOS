#!/usr/bin/env bash
# Regenerate the files made from syscalls.yaml, then the .i beside every .iasm.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --workspace --locked --offline
python3 scripts/syscalls.py

find kernel drivers modules userspace tests -name '*.iasm' | sort | while read -r source; do
    target/debug/invis-asm "$source" -o "${source%.iasm}.i"
    echo "assembled: $source"
done
