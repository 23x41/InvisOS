#!/usr/bin/env python3
"""An update where it is for: on a PC without Linux (crates/invis-box), in QEMU. A new InvisOS comes up, the key u
brings the old one back, and so does a kernel that stops. scripts/rebirth_test.py tries everything else, on
Linux. Skipped without KVM."""
import os
import shutil
import sys
import tempfile
from pathlib import Path

import box
import rebirth
from rebirth_test import HALTS, assemble, make_release, public_key, use


def main():
    if not shutil.which(box.QEMU) or not os.access("/dev/kvm", os.R_OK | os.W_OK):
        print("skipped: this needs QEMU and /dev/kvm")
        return
    box.build()
    with tempfile.TemporaryDirectory() as folder:
        place, tools = Path(folder), f"{box.ROOT}/target/debug"
        kernel, files = rebirth.built()
        changes = {"/bin/new": files["/bin/echo"]}
        extra = [public_key(place), *make_release(place, "good", 2, changes, ["/bin/cmp"], kernel),
                 *make_release(place, "halts", 3, changes, [], assemble(tools, place / "halts", HALTS))]
        disk = box.disk_with_accounts(folder, *extra, calm=True)
        machine = box.Box(folder, [disk])
        try:
            machine.sign_in()
            machine.run(use("good").strip())
            said = machine.run("rebirth begin", 90)
            assert "is ready: 2 files" in said, said
            # InvisOS can write to this disk, but not to the program on it or the kernel that runs.
            said = machine.run("mkfs /dev/disk3 || echo refused")
            assert "refused" in said, said
            machine.type("halt -r")
            machine.wait("Putting the new InvisOS in")
            machine.wait("Trying the new InvisOS")
            machine.wait("rebirth: it works")
            machine.sign_in()
            said = machine.run("new it is; cmp; rebirth")
            assert "it is\n" in said and "cmp: no such file" in said and "This is InvisOS 2" in said, said
            machine.type("halt -r")
            machine.wait("Press u now")
            machine.type("u", end="")
            machine.wait("Bringing the old InvisOS back")
            machine.wait("this is the old InvisOS again")
            machine.sign_in()
            said = machine.run("new; cmp; rebirth")
            assert "new: no such file" in said and "cmp: no such file" not in said and "nobody wrote" in said, said
            machine.run(use("halts").strip())
            machine.run("rebirth begin", 90)
            machine.type("halt -r")
            machine.wait("Trying the new InvisOS")
            machine.wait("it stopped: Ok\\(0\\)")
            machine.wait("Bringing the old InvisOS back")
            machine.wait("the new InvisOS didn't work")
            machine.sign_in()
            said = machine.run("new; rebirth")
            assert "new: no such file" in said, said
        finally:
            machine.close()
    print("a new InvisOS, the old one again, and one that stopped")


if __name__ == "__main__":
    main()
