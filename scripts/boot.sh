#!/usr/bin/env bash
# Links the kernel and the programs in userspace/, then boots InvisOS with each
# program as a named boot module: userspace/bin/sh.iasm becomes /bin/sh. Other
# arguments go to the VM, such as --deterministic or --trace FILE; a NAME=FILE
# argument adds a module. Ctrl-] stops the VM.
set -euo pipefail
cd "$(dirname "$0")/.."
make --quiet kernel userspace >&2
options=()
extra=()
for arg in "$@"; do
    case $arg in
        *=*) extra+=("$arg") ;;
        *) options+=("$arg") ;;
    esac
done
modules=()
while read -r image; do
    name=${image#build/root}
    modules+=("${name%.i}=$image")
done < <(find build/root -name '*.i' | sort)
exec target/debug/invis-vm "${options[@]}" build/kernel.i "${modules[@]}" "${extra[@]}"
