#!/usr/bin/env bash
# unused.sh IMAGE: succeeds if no machine is using the disk image IMAGE; otherwise it says which.
set -euo pipefail
image=$1
# The VM locks its disk.
flock --nonblock "$image" true || { echo "disk: InvisOS is running already" >&2; exit 1; }
# VirtualBox has no such lock. Its machine says which one it is (see virtualbox.sh).
if [ -e "$image.machine" ] && command -v VBoxManage >/dev/null &&
    VBoxManage list runningvms | grep -qF "\"$(cat "$image.machine")\""; then
    echo "disk: InvisOS is running in VirtualBox already" >&2
    exit 1
fi
