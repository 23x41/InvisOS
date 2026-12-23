#!/usr/bin/env python3
"""The sound card of crates/invis-box, AC'97: boots InvisOS in QEMU without Linux below it, plays the tones
of tests/session/chorus, and looks at every sample that QEMU's sound card got. This needs QEMU and KVM;
without them it only says so."""
import array
import os
import shutil
import subprocess
import sys
import tempfile

import box

TONE, BLOCKS = 64, 40


def saw(tone, count):
    return array.array("h", [((i * tone + 32768) % 65536) - 32768 for i in range(count)])


def longest_silence(samples):
    longest = length = 0
    for sample in samples:
        length = 0 if sample else length + 1
        longest = max(longest, length)
    return longest


def main():
    if not shutil.which(box.QEMU) or not os.access("/dev/kvm", os.R_OK | os.W_OK):
        print("skipped: it needs QEMU and KVM")
        return 0
    box.build()
    failures = []

    def check(name, right, seen=""):
        print("ok  " if right else "FAIL", name, "" if right else seen)
        if not right:
            failures.append(name)

    with tempfile.TemporaryDirectory() as directory:
        sing = f"{directory}/sing.i"
        library = [f"userspace/lib/{name}" for name in sorted(os.listdir(f"{box.ROOT}/userspace/lib")) if name.endswith(".i")]
        subprocess.run(["target/debug/invis-ld", "--base", "0x1_0000", "tests/session/chorus/sing.i", "--library",
                        *library, "-o", sing], check=True, cwd=box.ROOT)
        disk = box.disk_with_accounts(directory, f"/test/sing={sing}", calm=True)
        wav = f"{directory}/played"
        machine = box.Box(directory, [disk], network=(
            "-nic", "none", "-audiodev", f"wav,id=card,path={wav},out.frequency=48000", "-device", "AC97,audiodev=card"))
        try:
            machine.sign_in()
            check("a tone plays", machine.run(f"/test/sing {TONE} 256 {BLOCKS}") == "")
            check("two at once", machine.run("/test/sing 64 128 40 | /test/sing 0 256 40") == "")
            machine.run("sleep 1")
            machine.monitor.sendall(b"quit\n")
            machine.process.wait(10)
        except TimeoutError as error:
            check("the rest", False, error)
        finally:
            machine.close()
        with open(wav, "rb") as file:
            pairs = array.array("h", file.read()[44:])
        left, right = pairs[::2], pairs[1::2]
        begin = next((i for i, sample in enumerate(left) if sample), 0) - 1
        count = BLOCKS * 1024
        # The driver sets the volume that AC'97 calls unchanged, 8 of 31 steps down; QEMU makes it 190/255 as loud.
        wanted = [sample * 190 / 255 for sample in saw(TONE, count)]
        got = left[begin:begin + count]
        wrong = [i for i in range(min(count, len(got))) if abs(got[i] - wanted[i]) > 2]
        check("every sample is right, without a gap", len(got) == count and not wrong,
              f"{len(wrong)} of {len(got)} wrong, the first at {wrong[:1]}, {list(got[:4])}, {[round(got[i] / wanted[i], 4) for i in (100, 300, 480, 600)]}")
        check("the other ear has the opposite", all(abs(a + b) <= 2 for a, b in zip(got, right[begin:]) if a > -24000 ))
        rest = left[begin + count:]
        start = next((i for i, sample in enumerate(rest) if sample), len(rest))
        check("the second is there and has no gap", 0 < longest_silence(rest[start:start + count]) < 8,
              longest_silence(rest[start:start + count]))
    return len(failures) > 0


if __name__ == "__main__":
    sys.exit(main())
