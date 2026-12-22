#!/usr/bin/env bash
# qemu.sh [PACKED]: boots InvisOS in QEMU, without Linux underneath, from the same disk image as
# boot.sh: images/invisos.img, or the one in INVISOS_DISK. On a PC with an AMD processor it can then have
# guests: other systems, whose disks are on PACKED (PWNY's os/pack.py makes that). As root, possess starts them.
#
# INVISOS_SCREEN is the size of the screen, 1600x900 if not given. INVISOS_MEMORY is the machine's memory, 2G
# if not given, of which InvisOS takes 81 MiB and the guests what they need.
set -euo pipefail
packed=${1:+$(realpath "$1")}
cd "$(dirname "$0")/.."
command -v qemu-system-x86_64 >/dev/null || { echo "qemu: qemu-system-x86_64 is needed" >&2; exit 1; }
[ -w /dev/kvm ] || { echo "qemu: /dev/kvm can't be used; it needs KVM, and you in its group" >&2; exit 1; }
make --quiet kernel userspace >&2
image=${INVISOS_DISK:-images/invisos.img}
./scripts/disk.sh "$image"
(cd crates/invis-box && cargo build --quiet --release --locked --offline)
./scripts/box_disk.py target/box/x86_64-unknown-linux-gnu/release/invis-box build/kernel.i "$image.boot" "${INVISOS_SCREEN:-1600x900}"
options=(-enable-kvm -cpu host -m "${INVISOS_MEMORY:-2G}" -nic user,model=e1000 -rtc base=utc)
index=0
for disk in "$image.boot" "$image" ${packed:+"$packed"}; do
    options+=(-drive "file=$disk,format=raw,if=ide,index=$index")
    index=$((index + 1))
done
# The other machines look for this lock.
exec flock --nonblock --no-fork "$image" qemu-system-x86_64 "${options[@]}"
