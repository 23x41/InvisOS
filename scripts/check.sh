#!/usr/bin/env bash
# Check that the tools are present, opcodes.yaml and syscalls.yaml are valid, and the
# workspace compiles.
set -euo pipefail
cd "$(dirname "$0")/.."

missing=0
for tool in cargo rustc python3 git make; do
    if command -v "$tool" >/dev/null; then
        echo "tool: $tool ok"
    else
        echo "tool: $tool MISSING" >&2
        missing=1
    fi
done
python3 -c 'import yaml' || { echo "python: PyYAML MISSING" >&2; missing=1; }
[ "$missing" -eq 0 ] || exit 1

python3 scripts/check_opcodes.py
python3 scripts/syscalls.py --check
cargo check --workspace --locked --offline
(cd crates/invis-box && cargo check --release --locked --offline)
echo "check: all passed"
