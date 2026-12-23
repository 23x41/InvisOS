#!/usr/bin/env bash
# ova.sh [FILE]: makes FILE, build/InvisOS.ova if not given, which VirtualBox imports as a machine
# with InvisOS on a new disk: no accounts and no files, so it asks for them at its first boot. It is
# what GitHub's releases have, for people without Rust.
#
# Neither images/ nor the machines of VirtualBox are used: it all happens in a directory of its own.
set -euo pipefail
file=$(realpath -m "${1:-build/InvisOS.ova}")
cd "$(dirname "$0")/.."
command -v VBoxManage >/dev/null || { echo "ova: VirtualBox is needed" >&2; exit 1; }
tmp=$(mktemp -d)
export VBOX_USER_HOME=$tmp/home VBOX_IPC_SOCKETID=invisos-ova-$$
trap 'VBoxManage unregistervm InvisOS --delete >/dev/null 2>&1 || true; rm -rf "$tmp"' EXIT
mkdir "$tmp/home"
# The program would have this directory's path in it. Cargo adds this to the flags of its own.
export CARGO_BUILD_RUSTFLAGS="--remap-path-prefix=$PWD=/invisos"
INVISOS_DISK=$tmp/invisos.img INVISOS_MACHINE=InvisOS INVISOS_FOLDER=$tmp/machines INVISOS_PREPARE=1 \
    ./scripts/virtualbox.sh
# Whoever imports it may have no PulseAudio, or no Linux: there VirtualBox chooses.
VBoxManage modifyvm InvisOS --audio-driver default
mkdir -p "$(dirname "$file")"
rm -f "$file"
VBoxManage export InvisOS -o "$file" --ovf20 --options manifest,nomacs --vsys 0 --product InvisOS \
    --producturl https://github.com/23x41/InvisOS >/dev/null
echo "ova: made $file"
