#!/usr/bin/env bash
# system.sh ROOT: names every file that InvisOS consists of, but for the kernel, the accounts and the source
# (sources.sh): a line PATH=FILE for each. ROOT has the linked programs: ROOT/bin/sh.i is /bin/sh.
set -euo pipefail
root=$1
here=$(dirname "$0")/..
find "$root" -name '*.i' | sort | while read -r program; do
    path=${program#"$root"}
    echo "${path%.i}=$program"
done
echo "/etc/trust=$here/userspace/etc/trust"
for song in "$here"/userspace/songs/*; do
    echo "/lib/songs/$(basename "$song")=$song"
done
for page in "$here"/userspace/man/* "$here"/userspace/man/chapters/*; do
    [ -f "$page" ] || continue
    case $page in
        */chapters/*) echo "/lib/man/chapters/$(basename "$page")=$page" ;;
        *) echo "/lib/man/$(basename "$page")=$page" ;;
    esac
done
