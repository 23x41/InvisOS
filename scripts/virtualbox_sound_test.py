#!/usr/bin/env python3
"""Sound in VirtualBox: boots a temporary machine whose sound card writes what it plays to WAV files,
plays the tones of tests/session/chorus, alone and with the desktop busy, and looks for gaps.

Usage: virtualbox_sound_test.py [--keep DIRECTORY]. It needs VirtualBox, and is run by hand, like
virtualbox_test.py, whose temporary machine InvisOS-test it uses too. --keep copies the WAV files."""
import array
import glob
import os
import shutil
import subprocess
import sys
import tempfile
import time

import box as qemu
import virtualbox_test as vb

TONE, BLOCKS = 64, 40           # sing makes no more blocks
PAUSE = 4000                    # samples


def sounds_in(directory):
    """What the card played, the left ear only, split where it was silent for long: between two programs it
    stands still, and VirtualBox writes a fifth of a second of silence."""
    with open(f"{directory}/ac97DMAReadSD1-0.wav", "rb") as file:
        data = file.read()
    at = data.index(b"data") + 8
    left = array.array("h", data[at:len(data) - (len(data) - at) % 4])[::2]
    found, begin, last = [], None, 0
    for i, sample in enumerate(left):
        if sample:
            if begin is not None and i - last > PAUSE:
                found.append(left[begin:last + 1])
                begin = None
            begin = i if begin is None else begin
            last = i
    return found + ([left[begin:last + 1]] if begin is not None else [])


def longest_silence(part):
    longest = length = 0
    for sample in part:
        length = 0 if sample else length + 1
        longest = max(longest, length)
    return longest


def judge(directory, check):
    seconds = BLOCKS * 1024 / 48000
    wanted = {"a tone": (seconds - 0.1, seconds + 0.1), "two at once": (seconds - 0.1, 2 * seconds), "a song": (11, 13)}
    found = sounds_in(directory)
    # A pause in the middle of a sound would make it two.
    check("the card played three sounds", len(found) == len(wanted), [len(part) / 48000 for part in found])
    for (name, (least, most)), part in zip(wanted.items(), found):
        check(f"{name}: all of it is played", least < len(part) / 48000 < most, f"{len(part) / 48000:.2f} s")
        check(f"{name}: there is no gap", longest_silence(part) < 100, longest_silence(part))
    # A saw goes up by the same step each time, but where it starts again. Anything else is a jump.
    steps = [b - a for a, b in zip(found[0], found[0][1:])] if found else []
    jumps = [step for step in steps if abs(step - TONE) > 2 and step > -60000]
    check("a tone: every sample follows the one before", len(steps) > 1000 and not jumps, (len(steps), jumps[:8]))


def main():
    os.chdir(qemu.ROOT)
    if vb.state():
        sys.exit(f"virtualbox_sound_test: there is a machine called {vb.NAME} already; remove it first")
    failures = 0

    def check(name, good, output=""):
        nonlocal failures
        failures += not good
        print("ok  " if good else "FAIL", name, "" if good else output, flush=True)

    with tempfile.TemporaryDirectory() as directory:
        sing, sounds = f"{directory}/sing.i", f"{directory}/sounds"
        os.mkdir(sounds)
        subprocess.run(["target/debug/invis-ld", "--base", "0x1_0000", "tests/session/chorus/sing.i", "--library",
                        *sorted(glob.glob("userspace/lib/*.i")), "-o", sing], check=True)
        os.replace(qemu.disk_with_accounts(directory, f"/test/sing={sing}", calm=True), f"{directory}/disk")
        machine = vb.Box(directory)
        try:
            def prepare():
                subprocess.run(["scripts/virtualbox.sh"], check=True, env=machine.env | {"INVISOS_PREPARE": "1"})
                said = vb.manage("showvminfo", vb.NAME, "--machinereadable")
                return 'audio="none"' not in said and 'audio_out="on"' in said

            check("a new machine has a sound card", prepare())
            vb.manage("modifyvm", vb.NAME, "--audio-enabled", "off")
            check("one turned off stays off", not prepare())
            vb.manage("setextradata", vb.NAME, "InvisOS/Sound")
            check("a machine from before sound gets one", prepare())
            vb.manage("modifyvm", vb.NAME, "--audio-driver", "null")
            for key, value in (("Enabled", "1"), ("PathOut", sounds)):
                vb.manage("setextradata", vb.NAME, f"VBoxInternal2/Audio/Debug/{key}", value)
            machine.start()
            machine.sign_in()
            for name, line in (("a tone", f"/test/sing {TONE} 256 {BLOCKS}"),
                               ("two at once", f"/test/sing 64 128 {BLOCKS} | /test/sing 0 256 {BLOCKS}")):
                said = machine.run(line) + machine.run("echo $?")
                check(f"{name}: the program ends well", said.strip() == "0", said)
                time.sleep(2)
            machine.type("dirge /lib/songs/vigil")
            time.sleep(12)
        except TimeoutError as error:
            check("the rest", False, error)
        finally:
            if vb.state() not in (None, "poweroff"):
                vb.manage("controlvm", vb.NAME, "poweroff", check=False)
                time.sleep(2)
            vb.manage("unregistervm", vb.NAME, "--delete", check=False)
            for disk in ("disk", "disk.boot"):
                vb.manage("closemedium", "disk", f"{directory}/{disk}.vmdk", check=False)
        if "--keep" in sys.argv:
            shutil.copytree(sounds, sys.argv[sys.argv.index("--keep") + 1], dirs_exist_ok=True)
        judge(sounds, check)
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
