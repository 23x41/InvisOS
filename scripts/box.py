"""A machine of QEMU with InvisOS and no Linux below it (crates/invis-box): seen through its serial
port, typed at through its keyboard. KVM lets it have guests of its own, if the PC has an AMD processor."""
import fcntl
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
QEMU = "qemu-system-x86_64"
NAMES = {" ": "spc", "\n": "ret", "-": "minus", "=": "equal", "[": "bracket_left", "]": "bracket_right",
         ";": "semicolon", "'": "apostrophe", "`": "grave_accent", "\\": "backslash", ",": "comma",
         ".": "dot", "/": "slash", "\t": "tab"}
SHIFTED = dict(zip('!@#$%^&*()_+{}:"~|<>?', "1234567890-=[];'`\\,./"))


def missing():
    """Why this PC can't have such a machine with guests, or None."""
    if not shutil.which(QEMU):
        return f"there is no {QEMU}"
    if not os.access("/dev/kvm", os.R_OK | os.W_OK):
        return "/dev/kvm can't be used"
    with open("/proc/cpuinfo") as file:
        if not re.search(r"^flags.*\bsvm\b.*\bnpt\b", file.read(), re.M):
            return "the processor has no AMD-V"
    return None


def build():
    """What such a machine boots. One test at a time does this."""
    os.makedirs(f"{ROOT}/build", exist_ok=True)
    with open(f"{ROOT}/build/box.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        subprocess.run(["make", "--quiet", "kernel", "userspace"], check=True, stderr=subprocess.DEVNULL, cwd=ROOT)
        subprocess.run(["cargo", "build", "--quiet", "--release", "--locked", "--offline"], check=True,
                       cwd=f"{ROOT}/crates/invis-box")


def key_name(letter):
    if letter in SHIFTED or letter.isupper():
        letter = SHIFTED.get(letter, letter.lower())
        return f"shift-{NAMES.get(letter, letter)}"
    return NAMES.get(letter, letter)


def disk_with_accounts(directory, *programs, calm=False):
    """An image with InvisOS that has been booted once: root's password is rootpass. PROGRAMS are
    more files for it, as PATH=FILE. If it is calm, its start makes no sound."""
    image = f"{directory}/disk"
    with open(image, "wb") as file:
        file.truncate(64 << 20)
    subprocess.run(["scripts/install.sh", image, "build/kernel.i", "build/root", *programs], check=True, cwd=ROOT)
    subprocess.run(["target/debug/invis-vm", "--deterministic", "--disk", image, "build/kernel.i"], cwd=ROOT,
                   input=b"rootpass\nrootpass\nann\nannpass\nannpass\nroot\nrootpass\n" + b"echo > /etc/calm\n" * calm + b"halt\n",
                   stdout=subprocess.DEVNULL, check=True, timeout=60)
    return image


class Box:
    """NETWORK is QEMU's options for its network card, for example -nic user,model=e1000 for one with DHCP."""

    def __init__(self, directory, disks, memory="1G", screen="1024x768", network=("-nic", "none")):
        self.directory, self.seen, self.width = directory, 0, int(screen.split("x")[0])
        boot, self.serial, monitor = (f"{directory}/{name}" for name in ("boot", "serial", "monitor"))
        subprocess.run([sys.executable, "scripts/box_disk.py", "target/box/x86_64-unknown-linux-gnu/release/invis-box",
                        "build/kernel.i", boot, screen], check=True, cwd=ROOT)
        drives = [part for i, disk in enumerate([boot, *disks])
                  for part in ("-drive", f"file={disk},format=raw,if=ide,index={i}")]
        self.process = subprocess.Popen([QEMU, "-enable-kvm", "-cpu", "host", "-m", memory, "-display", "none",
                                         *network, "-serial", f"file:{self.serial}", "-monitor",
                                         f"unix:{monitor},server,nowait", *drives], stdin=subprocess.DEVNULL)
        self.monitor = socket.socket(socket.AF_UNIX)
        for _ in range(100):
            try:
                self.monitor.connect(monitor)
                break
            except OSError:
                time.sleep(0.05)
        self.monitor.settimeout(10)
        self.answer()

    def answer(self):
        text = b""
        while not text.endswith(b"(qemu) "):
            text += self.monitor.recv(4096)
        return text

    def tell(self, *commands):
        for command in commands:
            self.monitor.sendall(command.encode() + b"\n")
            self.answer()

    def close(self):
        self.monitor.close()
        self.process.kill()
        self.process.wait()

    def text(self):
        try:
            with open(self.serial, "rb") as file:
                return file.read().decode(errors="replace").replace("\r", "")
        except FileNotFoundError:
            return ""

    def wait(self, wanted, seconds=30):
        """What came since the last wait, up to and with `wanted`, a regular expression."""
        end = time.monotonic() + seconds
        while True:
            text = self.text()[self.seen:]
            found = re.search(wanted, text)
            if found:
                self.seen += found.end()
                return text[:found.end()]
            if time.monotonic() > end or self.process.poll() is not None:
                raise TimeoutError(f"{wanted!r} didn't come, only:\n{text}")
            time.sleep(0.02)

    def type(self, line, end="\n"):
        for letter in line + end:
            self.tell(f"sendkey {key_name(letter)} 10")
            time.sleep(0.025)

    def run(self, line, seconds=30):
        """What a command writes."""
        self.type(line)
        self.wait(re.escape(line) + "\n")
        return self.wait(r"(?:^|\n)[$#] ", seconds)[:-2]

    def mouse(self, *events):
        """How far right and down, and the buttons."""
        for x, y, buttons in events:
            self.tell(f"mouse_move {x} {y}", f"mouse_button {buttons}")
            time.sleep(0.05)

    def sign_in(self):
        """Clicks on "text login" in the desktop's login until it is there to be clicked on."""
        for _ in range(20):
            right = self.width // 2 - 76
            self.mouse(*[(-100, 100, 0)] * 17, *[(100, 0, 0)] * (right // 100), (right % 100, -27, 0),
                       (0, 0, 1), (0, 0, 0))
            try:
                self.wait("login: ", 2)
                break
            except TimeoutError:
                pass
        self.type("root")
        self.wait("Password: ")
        self.type("rootpass")
        self.wait(r"\n[$#] ")

    def picture(self, name):
        """The screen, as a PPM file."""
        self.tell(f"screendump {self.directory}/{name}.ppm")
        return f"{self.directory}/{name}.ppm"
