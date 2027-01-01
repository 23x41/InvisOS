#!/usr/bin/env bash
# passt.sh SOCKET PIDFILE: starts passt, which joins a VM started with --net SOCKET to the internet.
# It returns once the VM can connect, and passt ends with the VM; its process id is in PIDFILE.
# With DHCP it tells the machine that it is 10.0.2.15/24, that its gateway is 10.0.2.2, and
# which name server this computer uses; 10.0.2.3 is always that one too. If this computer has IPv6, the machine
# makes itself an address in the same network. Nobody can connect to the machine from outside, and it can't reach what
# listens only on this computer itself.
# INVISOS_LOOPBACK, for tests, is an address by which the machine does reach that.
set -euo pipefail
options=()
[ -z "${INVISOS_LOOPBACK:-}" ] || options=(--map-host-loopback "$INVISOS_LOOPBACK")
command -v passt >/dev/null || {
    echo "passt.sh: the program passt is needed; on Debian or Kali: sudo apt install passt" >&2
    exit 1
}
exec passt --quiet --one-off --socket "$1" --pid "$2" --mtu 1500 \
    --address 10.0.2.15 --netmask 24 --gateway 10.0.2.2 --dns-forward 10.0.2.3 \
    --no-map-gw --tcp-ports none --udp-ports none "${options[@]}"
