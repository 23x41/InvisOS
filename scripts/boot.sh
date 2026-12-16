#!/usr/bin/env bash
# Links the kernel and the programs in userspace/, then boots InvisOS from the disk
# image images/invisos.img, or the one in INVISOS_DISK. If there is no such image it
# makes one of 64 MiB; if the programs have changed it puts the new ones on it, and
# leaves the other files alone. Other arguments go to the VM, such as --deterministic,
# --trace FILE, --disk FILE for a second disk or --net SOCKET for a network card;
# --internet gives it a card with a way to the internet, see passt.sh; a NAME=FILE argument adds a boot
# module, which InvisOS shows as /boot/NAME. single=/dev/null gives a root shell without
# a login, to repair things. Ctrl-] stops the VM.
set -euo pipefail
cd "$(dirname "$0")/.."
make --quiet kernel userspace >&2
image=${INVISOS_DISK:-images/invisos.img}
if [ ! -e "$image" ]; then
    mkdir -p "$(dirname "$image")"
    truncate -s 64M "$image"
    rm -f "$image.programs"
fi
# What is on the image: the checksums of the programs, and of their source, which goes in
# /src, when they were last installed.
mapfile -t sources < <(./scripts/sources.sh)
programs=$(cd build/root && find . -name '*.i' | sort | xargs sha256sum)
programs+=$'\n'$(sha256sum "${sources[@]#*=}")
if [ "$programs" != "$(cat "$image.programs" 2>/dev/null)" ]; then
    echo "boot: installing the programs on $image" >&2
    ./scripts/install.sh "$image" build/kernel.i build/root "${sources[@]}"
    echo "$programs" >"$image.programs"
fi
options=()
internet=
modules=()
for arg in "$@"; do
    case $arg in
        *=*) modules+=("/${arg#/}") ;; # the kernel wants names that start with /
        --internet) internet=1 ;;
        *) options+=("$arg") ;;
    esac
done
if [ -n "$internet" ]; then
    cable=$(mktemp -d)
    trap 'rm -rf "$cable"' EXIT
    ./scripts/passt.sh "$cable/socket"
    target/debug/invis-vm --disk "$image" --net "$cable/socket" "${options[@]}" build/kernel.i "${modules[@]}"
    exit
fi
exec target/debug/invis-vm --disk "$image" "${options[@]}" build/kernel.i "${modules[@]}"
