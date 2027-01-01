#!/usr/bin/env bash
# virtualbox.sh [--headless]: boots InvisOS in VirtualBox, without Linux underneath, from the same
# disk image as boot.sh: images/invisos.img, or the one in INVISOS_DISK. The machine is called
# InvisOS, or as INVISOS_MACHINE says, and is made if there is none; its settings are then left
# alone, but for a sound card if it was made without one, and more memory if it has too little.
# --headless opens no window.
#
# INVISOS_SCREEN is the size of the screen, 1600x900 if not given. 1920x1080x2 has letters twice as
# large.
#
# For tests: INVISOS_SERIAL is a file for a copy of the console, and INVISOS_FOLDER the
# directory for a new machine. INVISOS_PREPARE=1 makes everything, but doesn't start.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v VBoxManage >/dev/null || { echo "virtualbox: VirtualBox is needed" >&2; exit 1; }
machine=${INVISOS_MACHINE:-InvisOS}
# MiB: 256 for InvisOS, and room for the virtual machine and its caches
memory=384
image=$(realpath -m "${INVISOS_DISK:-images/invisos.img}")
start=gui
[ "${1-}" != --headless ] || start=headless
# A saved machine remembers the disk as it was, so the disk mustn't change under it.
if VBoxManage showvminfo "$machine" --machinereadable 2>/dev/null | grep -q '^VMState="saved"'; then
    cat >&2 <<END
virtualbox: $machine is saved, not turned off. Start it in VirtualBox and type halt, or throw away what
virtualbox: it was doing, as if the power failed: VBoxManage discardstate $machine
END
    exit 1
fi
make --quiet kernel userspace >&2
./scripts/disk.sh "$image"
(cd crates/invis-box && cargo build --quiet --release --locked --offline)
./scripts/box_disk.py target/box/x86_64-unknown-linux-gnu/release/invis-box build/kernel.i "$image.boot" "${INVISOS_SCREEN:-1600x900}"
for disk in "$image.boot" "$image"; do
    ./scripts/vmdk.py "$disk" "$disk.vmdk"
done

if ! VBoxManage showvminfo "$machine" >/dev/null 2>&1; then
    echo "virtualbox: making the machine $machine" >&2
    VBoxManage createvm --name "$machine" --ostype Other_64 --register \
        ${INVISOS_FOLDER:+--basefolder "$INVISOS_FOLDER"} >/dev/null
    VBoxManage modifyvm "$machine" --memory "$memory" --vram 16 --cpus 1 --firmware bios --acpi on \
        --ioapic on --rtc-use-utc on --graphicscontroller vboxvga --mouse ps2 --keyboard ps2 \
        --boot1 disk --boot2 none --boot3 none --boot4 none \
        --nic1 nat --nic-type1 82540EM --cableconnected1 on
    VBoxManage storagectl "$machine" --name IDE --add ide --controller PIIX4
    # Without this the network's cable is only put in after five seconds.
    VBoxManage setextradata "$machine" VBoxInternal/Devices/e1000/0/Config/LinkUpDelay 0
    place=0
    for disk in "$image.boot" "$image"; do
        VBoxManage storageattach "$machine" --storagectl IDE --port 0 --device "$place" \
            --type hdd --medium "$disk.vmdk"
        # What InvisOS writes must really be on the disk when it is told so (Q25).
        VBoxManage setextradata "$machine" \
            "VBoxInternal/Devices/piix3ide/0/LUN#$place/Config/IgnoreFlush" 0
        place=$((place + 1))
    done
fi
has=$(VBoxManage showvminfo "$machine" --machinereadable | sed -n 's/^memory=//p')
if [ "$has" -lt "$memory" ]; then
    echo "virtualbox: giving $machine $memory MiB of memory instead of $has" >&2
    VBoxManage modifyvm "$machine" --memory "$memory"
fi
# The sound card is added once, also to machines made before InvisOS had sound: whoever then changes it in
# VirtualBox keeps what they chose. VirtualBox's own choice of a driver doesn't know PipeWire, and takes
# ALSA, which often can't open the card then, so PulseAudio's socket, which PipeWire has too, decides.
if [ "$(VBoxManage getextradata "$machine" InvisOS/Sound)" != "Value: 1" ]; then
    driver=default
    [ ! -S "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/pulse/native" ] || driver=pulse
    echo "virtualbox: giving $machine a sound card" >&2
    VBoxManage modifyvm "$machine" --audio-driver "$driver" --audio-controller ac97 --audio-codec ad1980 \
        --audio-enabled on --audio-out on --audio-in off
    VBoxManage setextradata "$machine" InvisOS/Sound 1
fi
echo "$machine" >"$image.machine"
if [ -n "${INVISOS_SERIAL-}" ]; then
    VBoxManage modifyvm "$machine" --uart1 0x3f8 4 --uartmode1 file "$INVISOS_SERIAL"
fi
[ -z "${INVISOS_PREPARE-}" ] || exit 0
VBoxManage startvm "$machine" --type "$start" >&2
