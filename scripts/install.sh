#!/usr/bin/env bash
# install.sh IMAGE KERNEL ROOT [PATH=FILE...]: puts the linked programs in ROOT on a
# disk image, as InvisOS's own install does it: ROOT/bin/sh.i becomes /bin/sh. An
# image without a file system gets one; on others, only the programs are replaced.
# The authorities for HTTPS become /etc/trust, songs go to /lib/songs and the pages of man to /lib/man. More files can be named. The image must exist; its size is the disk's.
set -euo pipefail
image=$1
kernel=$2
root=$3
shift 3
vm=$(dirname "$0")/../target/debug/invis-vm
modules=("/sbin/init=$root/sbin/install.i")
while read -r program; do
    path=${program#"$root"}
    modules+=("/new${path%.i}=$program")
done < <(find "$root" -name '*.i' | sort)
modules+=("/new/etc/trust=$(dirname "$0")/../userspace/etc/trust")
for song in "$(dirname "$0")"/../userspace/songs/*; do
    modules+=("/new/lib/songs/$(basename "$song")=$song")
done
for page in "$(dirname "$0")"/../userspace/man/* "$(dirname "$0")"/../userspace/man/chapters/*; do
    [ -f "$page" ] || continue
    case $page in
        */chapters/*) modules+=("/new/lib/man/chapters/$(basename "$page")=$page") ;;
        *) modules+=("/new/lib/man/$(basename "$page")=$page") ;;
    esac
done
for extra in "$@"; do
    modules+=("/new$extra")
done
# All of it doesn't fit in the machine's memory at once, so it boots for every 24 MiB. The first time it may need mkfs.
round() {
    local output
    output=$("$vm" --deterministic --disk "$image" "$kernel" "${modules[0]}" "$@" </dev/null 2>&1) || {
        echo "$output" >&2
        exit 1
    }
    if ! grep -q '^install: .* are on disk 0$' <<<"$output" || grep -q 'too many named modules' <<<"$output"; then
        echo "$output" >&2
        exit 1
    fi
}
now=("/new/sbin/mkfs=$root/sbin/mkfs.i")
room=$((24 << 20))
mapfile -t sizes < <(stat -L -c %s -- "${modules[@]#*=}")
[ "${#sizes[@]}" = "${#modules[@]}" ] || { echo "install.sh: a file is missing" >&2; exit 1; }
for i in "${!modules[@]}"; do
    [ "$i" = 0 ] || [ "${modules[i]}" = "${now[0]}" ] && continue
    if ((${#now[@]} > 0 && sizes[i] > room)); then
        round "${now[@]}"
        now=()
        room=$((24 << 20))
    fi
    now+=("${modules[i]}")
    room=$((room - sizes[i]))
done
[ "${#now[@]}" = 0 ] || round "${now[@]}"
