#!/usr/bin/env python3
"""Makes userspace/etc/trust, the authorities whose certificates InvisOS trusts, from Mozilla's list as
Debian's package `ca-certificates` has it. `make trust` runs it, by hand, when that package is newer.
install puts the file on the disk as /etc/trust."""
import base64
import ssl
import subprocess
import sys
import textwrap
from pathlib import Path

SOURCE = Path("/usr/share/ca-certificates/mozilla")
TARGET = Path(__file__).resolve().parent.parent / "userspace/etc/trust"
# What install keeps when it replaces the file begins with this line, which is also in install.veil.
LAST_LINE = "# Add your own below this line. They stay when InvisOS is updated."


def pem(der):
    body = "\n".join(textwrap.wrap(base64.b64encode(der).decode(), 64))
    return f"-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n"


def main():
    files = sorted(SOURCE.glob("*.crt"))
    if not files:
        sys.exit(f"trust.py: there is nothing in {SOURCE}; is ca-certificates installed?")
    version = subprocess.run(["dpkg-query", "-W", "-f", "${Version}", "ca-certificates"],
                             check=True, capture_output=True, text=True).stdout
    parts = [f"# Authorities that InvisOS trusts: Mozilla's list, from Debian's ca-certificates {version}.\n"
             "# Made by make trust. Only what is between BEGIN and END counts.\n"]
    for file in files:
        name = file.stem.encode("ascii", "replace").decode().replace("_", " ")
        parts.append(f"\n# {name}\n" + pem(ssl.PEM_cert_to_DER_cert(file.read_text())))
    TARGET.parent.mkdir(exist_ok=True)
    TARGET.write_text("".join(parts) + f"\n{LAST_LINE}\n", encoding="ascii")
    print(f"{TARGET}: {len(files)} authorities, version {version}")


if __name__ == "__main__":
    main()
