#!/usr/bin/env bash
# Links each program in userspace/bin and userspace/sbin with the library, at the
# user base address, into ROOT (build/root if not given): userspace/bin/sh.i becomes
# ROOT/bin/sh.i, which boot.sh gives InvisOS as /bin/sh. The kernel modules in modules/ go
# there as they are, since the kernel links them: they become /lib/modules/NAME.
set -euo pipefail
cd "$(dirname "$0")/.."
root=${1:-build/root}
for source in userspace/bin/*.i userspace/sbin/*.i; do
    dir=$root/$(basename "$(dirname "$source")")
    mkdir -p "$dir"
    target/debug/invis-ld --base 0x1_0000 "$source" --library userspace/lib/*.i -o "$dir/$(basename "$source")"
done
mkdir -p "$root/lib/modules"
cp modules/*.i "$root/lib/modules"
