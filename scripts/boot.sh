#!/usr/bin/env bash
# Links the kernel and the programs in userspace/, then boots InvisOS from the disk
# image images/invisos.img, or the one in INVISOS_DISK. If there is no such image it
# makes one of 128 MiB; if the programs have changed it puts the new ones on it, and
# leaves the other files alone. Other arguments go to the VM, such as --deterministic,
# --trace FILE, --disk FILE for a second disk or --net SOCKET for a cable to another VM; a
# NAME=FILE argument adds a boot module, which InvisOS shows as /boot/NAME. single=/dev/null
# gives a root shell without a login, to repair things. Ctrl-] stops the VM.
#
# The machine has a way to the internet, see passt.sh, unless there is --offline, --net or
# --deterministic. Without passt it starts all the same.
set -euo pipefail
cd "$(dirname "$0")/.."
make --quiet kernel userspace >&2
image=${INVISOS_DISK:-images/invisos.img}
./scripts/disk.sh "$image"
options=()
internet=1
modules=()
for arg in "$@"; do
    case $arg in
        *=*) modules+=("/${arg#/}") ;; # the kernel wants names that start with /
        --offline) internet= ;;
        --net | --deterministic) internet= options+=("$arg") ;;
        *) options+=("$arg") ;;
    esac
done
if [ -n "$internet" ]; then
    cable=$(mktemp -d)
    # passt ends with the VM, but not if the VM never came to it.
    trap 'pkill --pidfile "$cable/pid" -x "passt.*" 2>/dev/null || true; rm -rf "$cable"' EXIT
    if ./scripts/passt.sh "$cable/socket" "$cable/pid"; then
        target/debug/invis-vm --disk "$image" --net "$cable/socket" "${options[@]}" build/kernel.i "${modules[@]}"
        exit
    fi
    echo "boot: there is no network this time; --offline leaves this message out" >&2
fi
exec target/debug/invis-vm --disk "$image" "${options[@]}" build/kernel.i "${modules[@]}"
