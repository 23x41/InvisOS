#!/usr/bin/env bash
# Regenerate the files made from syscalls.yaml and the pages that man shows, then the .i
# of every .iasm and of every program in .veil.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --workspace --locked --offline
python3 scripts/syscalls.py
(cd scripts && python3 manpages.py)
# No file needs what another one becomes, so they are done several at a time.
find kernel drivers modules userspace packages tests -name '*.iasm' | sort |
    xargs -P 6 -I{} sh -c 'target/debug/invis-asm "$1" -o "${1%.iasm}.i" && echo "assembled: $1"' sh {}

# The Veil compiler is one of those programs. If it changes, the new one has to make them
# all again, itself included, until nothing changes any more.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
compiler=userspace/bin/manifest.i
for round in 1 2 3 4; do
    before=$(cat "$compiler")
    scripts/manifest.py "$tmp"
    (cd "$tmp" && find . -name '*.iasm' | sed 's|^\./||' | sort) |
        xargs -P 6 -I{} sh -c 'target/debug/invis-asm "$1/$2" -o "${2%.iasm}.i" && echo "compiled: ${2%.iasm}.veil"' sh "$tmp" {}
    [ "$before" != "$(cat "$compiler")" ] || exit 0
    echo "assemble: the compiler has changed, so once more ($round)"
done
echo "assemble: the compiler keeps making itself differently" >&2
exit 1
