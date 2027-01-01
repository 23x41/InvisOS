# Scripts and settings {#scripts}

The `make` commands are thin. The work happens in `scripts/`:

| File | Run by | Job |
| --- | --- | --- |
| `check.sh` | `make check` | Looks for tools, validates opcodes, runs `cargo check` offline |
| `check_opcodes.py` | `check.sh`, the hook | Checks fields, ranges, duplicates and operand kinds in `opcodes.yaml` |
| `syscalls.py` | `make invis`, `check.sh`, `test.sh` | Checks `syscalls.yaml`, and writes the files made from it and the opcode table for `asm` |
| `manpages.py` | `make invis`, `test.sh` | Writes the pages that `man` shows, from the comments at the top of the programs and from this manual |
| `manifest.py` | `make invis`, `test.sh` | Boots InvisOS and lets its compiler turn programs in Veil into assembly |
| `veil.py` | By hand, git | `show` prints a `.veil` file in readable form, `hide` makes one |
| `userspace.sh` | `make userspace`, `test.sh` | Links each program with the library |
| `boot.sh` | `make run` | Links everything and boots InvisOS from its disk image, with `passt` unless there is `--offline`; passes other arguments to the VM |
| `disk.sh` | `boot.sh`, `virtualbox.sh` | Makes or updates the disk image, unless a machine is using it |
| `unused.sh` | `disk.sh`, `enlarge.sh` | Fails if a machine is using the disk image |
| `enlarge.sh` | `make enlarge` | Makes the disk image larger, with InvisOS's own `enlarge`, on a copy that it checks first |
| `virtualbox.sh` | `make virtualbox` | Makes the boot disk and the VirtualBox machine, and starts it |
| `ova.sh` | `make ova` | Makes the file that VirtualBox imports, for a release. Uses neither your disk image nor your machines |
| `box_disk.py` | `virtualbox.sh` | Puts the VM without Linux, and the kernel, on a disk that a PC can boot |
| `vmdk.py` | `virtualbox.sh` | Writes the small file that describes a disk image to VirtualBox |
| `virtualbox_test.py` | By hand | Boots a VirtualBox machine of its own, types at it, and removes it |
| `virtualbox_sound_test.py` | By hand | Records what the sound card of such a machine plays, and looks for gaps |
| `qemu.sh` | By hand | Boots InvisOS in QEMU, without Linux below it, with a disk of [guests](#guests) |
| `box.py` | `guest_test.py`, `systems_test.py` | Starts such a machine for a test, types at it, and reads its serial port |
| `sound_test.py` | `test.sh` | Plays tones on the sound card of a machine in QEMU, and checks each sample |
| `guest_test.py` | `test.sh` | Lets InvisOS have small guests, made for the test |
| `systems_test.py` | `test.sh`, or by hand with a packed disk | Lets InvisOS have CATG64 and PwnSlopSy as guests |
| `install.sh` | `disk.sh`, `test.sh` | Boots InvisOS's own installer, once for every 24 MiB or 200 files, to put the programs and `/etc/trust` on a disk image |
| `net_test.py` | `test.sh` | Joins two machines with a bad cable and checks that they can talk |
| `passt.sh` | `boot.sh` | Starts `passt`, which joins a machine to the internet |
| `ward_test.py` | `test.sh` | Tries the firewall, with packets made by hand, on the cable of `net_test.py` |
| `six_test.py` | `test.sh` | Tries IPv6 between two machines on that cable, with a router and a far server of its own |
| `ouija_test.py` | `test.sh` | Tries every command of `ouija` between two machines, with the cable of `net_test.py` |
| `tether_test.py` | `test.sh` | Ties programs on two machines together, with the same cable, only worse |
| `internet_test.py` | By hand | Boots as `make run` does, then pings, looks up a name, and downloads files, which must be the same as on Linux. `get` must also refuse bad `https` servers, which the script starts on your computer. Also boots without `passt`. Needs Python's `cryptography` |
| `signatures.py` | By hand | Makes the cases of the disk test `signatures`, with OpenSSL. Needs Python's `cryptography` |
| `certificates.py` | By hand | Makes the cases of the disk test `certificates`, and asks OpenSSL about each. Needs a connection and Python's `cryptography` |
| `conversations.py` | By hand | Makes the cases of the disk test `conversations`: records OpenSSL's server, and plays a bad one, with OpenSSL's client as the judge. Needs `openssl` and Python's `cryptography` |
| `crumbs.py` | By hand | Makes the visits of the disk test `crumbs`: which cookies Chromium sends back. Needs `chromium` and `openssl`, but no connection |
| `knells.py` | By hand | Makes the WAV files of the disk test `knells`, and works out what `dirge -o` must make of each; also the sounds of the screen test `player` |
| `likeness.py` | By hand | Makes the pictures of the disk test `likenesses`, of every kind of PNG, JPEG and GIF, and the pixels that Pillow reads in them. Needs Pillow and `cjpeg` |
| `palls.py` | By hand | Makes the random pages of the disk test `palls`, and asks Chromium how each element looks. Needs `chromium` and Pillow |
| `hems.py` | By hand | Makes the random pages of the disk test `hems`, and asks Chromium where each picture in them is. Needs `chromium` |
| `pages.py` | By hand | Makes the trees that the disk test `skeletons` expects, and the tables of `signs.veil`. Needs Python's `html5lib` |
| `reliquary.py` | `make reliquary`, `test.sh --files` | Makes the packages for `relic` and signs their list; `--check` says whether `reliquary/` fits `packages/`, `--tests` makes the cases of `relics` and `reburial` with `reliquary_tests.py` |
| `rebirth.py` | `make rebirth`, `disk.sh`, `test.sh --files` | Makes a release of InvisOS for `rebirth`, signed with the same key; `--check` says whether `rebirth/` holds together, `--here` which release the repository is |
| `trust.py` | `make trust` | Makes `userspace/etc/trust`, the authorities for HTTPS, from Debian's package `ca-certificates` |
| `sources.sh` | `disk.sh`, `test.sh` | Names the source files that go in `/src` on the disk |
| `system.sh` | `install.sh`, `rebirth.py` | Names all other files of InvisOS: programs, songs, pages of `man` and `/etc/trust` |
| `check_disk.py` | `test.sh`, or by hand | Checks the file system in a disk image. `--list` shows its files |
| `stop_test.py` | `test.sh` | Stops a session after every number of disk writes and sees that it recovers |
| `enlarge_test.py` | `test.sh` | Enlarges disks, and stops that after every number of disk writes |
| `rebirth_test.py` | `test.sh` | Puts good and bad releases in, with releases and a key of its own, and stops the machine in between |
| `rebirth_box_test.py` | `test.sh` | The same in QEMU, without Linux below InvisOS |
| `test.sh` | `make test`, the hook | All tests, including linking and booting the kernel. With `--files`, only those about files |
| `picture.py` | `test.sh`, `virtualbox_test.py`, or by hand | Compares a picture of the screen with the expected one |
| `check_invisible.py` | `test.sh` | Looks for characters where they don't belong |
| `assemble.sh` | `make invis` | Regenerates the files made from `syscalls.yaml` and `opcodes.yaml`, then assembles every `.iasm` and compiles every program in Veil |
| `build_manual.py` | `make manual`, `test.sh --check` | Builds this PDF, or checks that it is current |
| `hooks/pre-commit` | git | Exports what is staged to a temporary directory and checks it there |

The hook looks at a clean export because the working files can differ from what is staged.

Other settings:

| File | Purpose |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | The workspace. Version 0.0.0, Rust edition 2024, never published. Debug builds are optimised, because the tests run whole systems |
| `.gitattributes` | Keeps git from altering `.i` and `.veil` files and the PDF |
| `.editorconfig` | Keeps editors from altering `.i` and `.veil` files and `docs/PLAN.md` |
| `.gitignore` | Leaves out `target/`, `build/` and generated images |

`cargo fmt` and `cargo clippy` aren't part of the workflow, as they weren't installed on the
development machine when the project was set up.

The license is MIT; see `LICENSE`.
