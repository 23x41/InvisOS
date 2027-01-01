#!/usr/bin/env bash
# enlarge.sh [SIZE]: makes the disk of InvisOS larger, images/invisos.img or the one in
# INVISOS_DISK: SIZE in all, such as 512M or 1G; 256M if not given. Every file stays.
#
# InvisOS does it itself, with /sbin/enlarge, on a copy. Only if that has no errors and the same
# files does it take the place of the disk, which is kept as IMAGE.before.
set -euo pipefail
cd "$(dirname "$0")/.."
image=${INVISOS_DISK:-images/invisos.img}
stop() {
    echo "enlarge: $1" >&2
    exit 1
}
[ -f "$image" ] || stop "there is no disk $image; make run makes one"
image=$(realpath "$image")
size=$(numfmt --from=iec -- "${1:-256M}" 2>/dev/null) || stop "$1 is not a size such as 512M or 1G"
old=$(stat -c %s "$image")
((size % 4096 == 0)) || stop "a disk is a whole number of blocks of 4096 bytes"
# At each boot fsck has the whole inode table in memory, a 128th of the disk.
((size <= 2 << 30)) || stop "2G is the most: older machines check the disk in 64 MiB of memory"
((size > old)) || stop "the disk has $((old >> 20)) MiB already; give a larger SIZE, up to 2G"
./scripts/unused.sh "$image"
# A saved machine remembers the disk as it was.
if [ -e "$image.machine" ] && command -v VBoxManage >/dev/null &&
    VBoxManage showvminfo "$(cat "$image.machine")" --machinereadable 2>/dev/null | grep -q '^VMState="saved"'; then
    stop "$(cat "$image.machine") is saved in VirtualBox, not turned off; start it there and type halt"
fi
# Nobody may start it meanwhile.
exec 9<"$image"
flock --nonblock 9 || stop "InvisOS is running already"
make --quiet kernel userspace >&2

new=$image.larger
tmp=$(mktemp -d)
trap 'rm -rf "$tmp" "$new"' EXIT
cp --sparse=always --preserve=mode "$image" "$new"
truncate -s "$size" "$new"
# With an empty first disk there is no root file system, and init starts a shell.
truncate -s 4096 "$tmp/empty"
modules=()
for program in sbin/init bin/sh bin/echo sbin/fsck sbin/enlarge; do
    modules+=("/$program=build/root/$program.i")
done
printf '%s\n' 'fsck -r /dev/disk1' 'enlarge /dev/disk1' 'fsck /dev/disk1 && echo enlarged' |
    target/debug/invis-vm --deterministic --disk "$tmp/empty" --disk "$new" build/kernel.i "${modules[@]}" \
        >"$tmp/said" 2>&1 9<&- || { cat "$tmp/said" >&2; stop "it failed; your disk is as it was"; }
grep -qx enlarged "$tmp/said" || { cat "$tmp/said" >&2; stop "it failed; your disk is as it was"; }
# --stopped: the old one may still have what fsck -r repairs at the next boot.
python3 scripts/check_disk.py --stopped --list "$image" >"$tmp/before" || stop "your disk has errors; boot it once, which repairs it"
python3 scripts/check_disk.py --list "$new" >"$tmp/after" || stop "the larger disk has errors; your disk is as it was"
cmp -s "$tmp/before" "$tmp/after" || stop "the larger disk has other files; your disk is as it was"
sync "$new"
ln -f "$image" "$image.before"
mv -f "$new" "$image"
[ ! -e "$image.vmdk" ] || ./scripts/vmdk.py "$image" "$image.vmdk"
echo "enlarge: $image has $((size >> 20)) MiB now, and the same $(wc -l <"$tmp/after") files" >&2
echo "enlarge: the old disk is $image.before; delete it when you have seen that all is well" >&2
