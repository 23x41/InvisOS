#!/usr/bin/env bash
# disk.sh IMAGE: makes the disk image IMAGE of 128 MiB with InvisOS on it, or if there is one, puts
# the new programs on it if they have changed. Run make kernel userspace first. It stops if a
# machine is using the image.
set -euo pipefail
cd "$(dirname "$0")/.."
image=$1
if [ ! -e "$image" ]; then
    mkdir -p "$(dirname "$image")"
    truncate -s 128M "$image"
    rm -f "$image.programs"
fi
./scripts/unused.sh "$image"
# What is on the image: the checksums of the programs, and of their source, which goes in
# /src, the songs and the pages of man, when they were last installed.
mapfile -t sources < <(./scripts/sources.sh)
programs=$(cd build/root && find . -name '*.i' | sort | xargs sha256sum)
programs+=$'\n'$(sha256sum "${sources[@]#*=}" userspace/etc/trust userspace/songs/* \
    userspace/man/chapters/* $(find userspace/man -maxdepth 1 -type f | sort))
# An InvisOS that renewed itself from a boot disk (rebirth) has other programs, and may use the second kernel there.
if [ -f "$image.boot" ]; then
    numbers=($(od -An -v -t u8 -j $((127 * 4096 + 16)) -N 32 "$image.boot"))
    programs+=$'\n'"boot ${numbers[0]} ${numbers[3]}"
else
    programs+=$'\n'"boot 0 0"
fi
if [ "$programs" != "$(cat "$image.programs" 2>/dev/null)" ]; then
    echo "disk: installing the programs on $image" >&2
    # Which release this is, if it is one
    here=$(./scripts/rebirth.py --here)
    if [ -n "$here" ]; then
        echo "$here" >"$image.here"
        sources+=("/lib/rebirth/here=$image.here")
    fi
    ./scripts/install.sh "$image" build/kernel.i build/root "${sources[@]}"
    rm -f "$image.here"
    echo "$programs" >"$image.programs"
fi
