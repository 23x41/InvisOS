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
if [ "$programs" != "$(cat "$image.programs" 2>/dev/null)" ]; then
    echo "disk: installing the programs on $image" >&2
    ./scripts/install.sh "$image" build/kernel.i build/root "${sources[@]}"
    echo "$programs" >"$image.programs"
fi
