#!/usr/bin/env python3
"""Describes a plain disk image to VirtualBox, which then reads and writes that same file.

Usage: vmdk.py IMAGE DESCRIPTION

Writes DESCRIPTION, in IMAGE's directory, unless it already describes a disk of that size.
VirtualBox knows a disk by the number in it, which comes from the path, so that a disk that is
made again is still the same one."""
import os
import sys
import uuid


def main():
    image, description = sys.argv[1:]
    sectors = os.path.getsize(image) // 512
    extent = f'RW {sectors} FLAT "{os.path.basename(image)}" 0\n'
    if os.path.exists(description):
        with open(description) as file:
            if extent in file:
                return
    number = uuid.uuid5(uuid.NAMESPACE_URL, "file://" + os.path.abspath(image))
    cylinders = min(sectors // (16 * 63), 16383)
    with open(description, "w") as file:
        file.write(f"""# Disk DescriptorFile
version=1
CID={uuid.uuid4().hex[:8]}
parentCID=ffffffff
createType="monolithicFlat"

# Extent description
{extent}
# The disk Data Base
#DDB

ddb.virtualHWVersion = "4"
ddb.adapterType="ide"
ddb.geometry.cylinders="{cylinders}"
ddb.geometry.heads="16"
ddb.geometry.sectors="63"
ddb.uuid.image="{number}"
ddb.uuid.parent="00000000-0000-0000-0000-000000000000"
ddb.uuid.modification="00000000-0000-0000-0000-000000000000"
ddb.uuid.parentmodification="00000000-0000-0000-0000-000000000000"
""")


if __name__ == "__main__":
    main()
