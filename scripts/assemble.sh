#!/usr/bin/env bash
# Regenerate the files made from syscalls.yaml, then the .i of every .iasm and of every
# program in .veil.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --workspace --locked --offline
python3 scripts/syscalls.py
find kernel drivers modules userspace tests -name '*.iasm' | sort | while read -r source; do
    target/debug/invis-asm "$source" -o "${source%.iasm}.i"
    echo "assembled: $source"
done

# The Veil compiler is one of those programs. If it changes, the new one has to make them
# all again, itself included, until nothing changes any more.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
compiler=userspace/bin/manifest.i
for round in 1 2 3 4; do
    before=$(cat "$compiler")
    scripts/manifest.py "$tmp"
    while read -r made; do
        source=${made#"$tmp/"}
        target/debug/invis-asm "$made" -o "${source%.iasm}.i"
        echo "compiled: ${source%.iasm}.veil"
    done < <(find "$tmp" -name '*.iasm' | sort)
    [ "$before" != "$(cat "$compiler")" ] || exit 0
    echo "assemble: the compiler has changed, so once more ($round)"
done
echo "assemble: the compiler keeps making itself differently" >&2
exit 1
