#!/usr/bin/env bash
# passt.sh SOCKET: starts passt, which joins a VM started with --net SOCKET to the internet.
# It returns once the VM can connect, and passt ends with the VM. The machine is
# 10.0.2.15/24, its gateway 10.0.2.2 and its name server 10.0.2.3. Nobody can connect to
# it from outside, and it can't reach what listens only on this computer itself.
set -euo pipefail
command -v passt >/dev/null || {
    echo "passt.sh: the program passt is needed; on Debian or Kali: sudo apt install passt" >&2
    exit 1
}
exec passt --quiet --one-off --socket "$1" --ipv4-only --mtu 1500 \
    --address 10.0.2.15 --netmask 24 --gateway 10.0.2.2 --dns-forward 10.0.2.3 \
    --no-map-gw --tcp-ports none --udp-ports none
