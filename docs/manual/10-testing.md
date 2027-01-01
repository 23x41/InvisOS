# Testing {#testing}

`make test` runs everything. It needs no network connection and takes about four minutes once the tools are built.

## What is tested

| Test | Where | Passes when |
| --- | --- | --- |
| Unit tests | In the Rust files, `#[cfg(test)]` | `cargo test` passes |
| Assembly matches | Every `.iasm` | It produces exactly the committed `.i` |
| Veil matches | Every program in `.veil` | The compiler, running in InvisOS, and the assembler produce exactly the committed `.i`, that of the compiler too |
| Round trip | Every `.i` | Disassembling and reassembling gives the same bytes |
| Hidden characters | Every file | `.i` files hold only the three characters, `.veil` files hold Veil, and readable files hold none |
| Acceptance programs | `tests/acceptance/` | Output, or trap message, is exactly as expected |
| System tests | `tests/system/` | The kernel runs the programs with exactly the expected output, the same way twice |
| Session tests | `tests/session/` | Typed at the shell, the keys give exactly the expected screen, the same way twice |
| Disk tests | `tests/disk/` | The same for systems that boot several times from a disk; after each boot an independent checker finds no error on it |
| Screen tests | `tests/screen/` | What is typed and what the pointer does, at fixed times, gives the expected pictures, pixel for pixel |
| Network test | `scripts/net_test.py` | Two machines, of which one gets its address from a DHCP server in the test, find each other, take the time from a server in the test, look up names and send files both ways, while a cable between them checks every frame and loses or damages one in ten |
| The firewall | `scripts/ward_test.py` | A stranger on the cable knocks at a machine with packets made by hand, and with the firewall gets no answer, also if they pretend to come from the machine itself; rules let some in and keep some from going out |
| IPv6 | `scripts/six_test.py` | Two machines find each other without settings, get addresses from a router in the test, and reach a host behind it that takes only small packets; they don't believe a router who lies, take another address if somebody has theirs, go back to IPv4 when IPv6 leads nowhere, and survive 1500 packets of nonsense |
| `ouija` | `scripts/ouija_test.py` | Two machines use every command of `ouija` with each other, some of them while the cable loses and damages frames |
| A larger disk | `scripts/enlarge_test.py` | `enlarge` makes disks of several sizes larger and keeps every file, also if the machine stops after any disk write; what it must refuse stays as it was |
| Updates | `scripts/rebirth_test.py` | `rebirth` puts a new InvisOS in and brings the old one back. Kernels that are damaged, hang or stop, and systems without a shell or with a broken init, must end with the old one. Lists that are forged, old or make no sense change nothing, nor does a full disk. The machine stops after every disk write while files change and come back, and after every 97th while a release is fetched; then it must be one version or the other, whole |
| Updates, without Linux | `scripts/rebirth_box_test.py` | The same in QEMU, once: a good version, the key `u`, and a kernel that stops. Without KVM it is skipped, and says so |
| Two players | `scripts/tether_test.py` | Programs on two machines say thousands of numbers to each other with `tether.veil`, as games do, while the cable harms three frames in ten and strangers send packets too |
| Sound card | `scripts/sound_test.py` | In QEMU, without Linux below InvisOS, every sample of a tone reaches the AC'97 card, and two programs play together without a gap. Without KVM it is skipped, and says so |
| Guests | `scripts/guest_test.py` | In QEMU, without Linux below InvisOS, two guests of a few instructions stop for exactly the expected reasons, and one uses its disk, screen, keyboard and serial port under `possess`. A third sends and gets frames, and fills the rings of its network card with nonsense. Without KVM or an AMD processor it is skipped, and says so |
| Real systems | `scripts/systems_test.py` | CATG64 and PwnSlopSy reach their prompts as guests and answer, each alone and both together, also while CATG64 shows its desktop. They get addresses and ping each other, and InvisOS pings them. It needs a disk with both, `images/guests.img` or what `INVISOS_GUESTS` names, made as in [Guests](#guests). Without one it is skipped, and says so |
| Pages of `man` | `userspace/man/` | They are what the sources and this manual say |
| Generated files | `include/syscalls.inc`, `kernel/syscall_table.inc`, `calls.iasm`, `calls.veil`, `errors.veil`, `numbers.veil`, `opcodes.veil` and `invisfs.veil` in `userspace/lib/` | They match `syscalls.yaml`, `opcodes.yaml` and `include/invisfs.inc` |
| Debugger sessions | `tests/debugger/` | Every line of output is exactly as expected |
| Manual | `MANUAL/`, `docs/manual/` | The PDF was built from the current sources |

The golden file `tests/golden/opcodes.iasm` uses every opcode once. It protects the promise
that existing encodings never change: if one does, its `.i` no longer matches.

`tests/acceptance/cpu.iasm` checks the VM's instructions one by one. Before each check it puts
the check's number in `r31`. It exits with 0, or with the number of the first check that
failed, so a failure with status 37 means: look for `; 37` in the source. `tests/acceptance/float.iasm` does the same for
floating point; the VM's own tests compare millions of results of `FSQRT` and `FMA` with the host's.

`scripts/virtualbox_test.py` isn't part of `make test` either: it needs VirtualBox and a connection. Run it after a change to
`crates/invis-box`, the VM or the disk scripts. It makes a machine called `InvisOS-test`, types at its keyboard, reads its serial port, and
removes it again.

`scripts/internet_test.py` is not part of `make test`, since it needs `passt` and a connection. Run it
by hand after changing the network or `boot.sh`: it boots the way `make run` does, with and without `passt`.

## Adding an acceptance program

1. Write `tests/acceptance/NAME.iasm`.
2. Add **one** of these beside it:
    - `NAME.expected`, the exact console output. The program must exit with status 0.
    - `NAME.trap`, the exact message without `invis-vm: `, such as
      `trap at pc 4: division by zero`. The program must trap.
3. Run `make invis` and then `make test`.

For a program in several modules, make a directory `NAME/` with the `.iasm` files and put
`NAME.expected` beside the directory. The modules are linked in alphabetical order. A file
`NAME/link` can name more `.i` files to link after them, one path per line; that is how
`tests/acceptance/allocators/` tests the kernel's buddy and slab allocators on their own.
Acceptance programs get no console input and are stopped after 10 seconds.

## Adding a system test

A system test runs user programs under the kernel. Make a directory `tests/system/NAME/` with
one `.iasm` per program, each a module with `.global start`, and put the exact console output
in `tests/system/NAME.expected`. The test script links the kernel from `kernel/*.i` and `drivers/*.i`, links each
program at `0x1_0000`, and boots them in name order, so the first gets id 1. It runs the whole
test twice in deterministic mode with `--trace`: the output must match and end with status 0,
and the two traces must be identical. That last check is Phase 1's test that runs repeat
exactly.

The programs can include `tests/system/user.inc` for the system call numbers and a few
routines. Make the expected file by running the test once, then read it line by line: the
free-frame counts at the start and the end should be equal.

## Adding a session test

A session test boots InvisOS with all of `userspace/` and types `tests/session/NAME.input` at
the console, a line whenever the system waits for one. `NAME.expected` is the whole screen,
echo included, and the machine must end with status 0. Control characters work too: the bytes
3 for Ctrl-C and 4 for Ctrl-D. Programs the session needs go in `tests/session/NAME/`, are
linked with the library, and can be run as `/test/FILE`.

`veil/` has a program that goes through the words of the language, `words`, and one whose checks fail, `fall`.
`signals/` has a program that checks signals, pipes and errors one by one. `processes/` has one with
85 checks of threads, locks, shared memory, mailboxes, alarms, priorities and sessions. `tour` is the
example session in [The shell and programs](#shell).

`terminals/` has a program that runs shells on two terminals of its own.

With a file `NAME.sound` the machine has a sound card, and what it played, a WAV file, must have the checksum in that file. Listen to it, or
better measure it, before you renew the checksum. `chorus` plays tones, two of them at once, and `hymn` songs. `crowded` makes a tone while twelve programs compute, and must never be late. `reals` calculates with real numbers. `crowns`
counts how many ways a game of chess can go, which others have counted too, so it shows that the rules in `crown.veil` are right.

`secrets/` checks the hashes and the cipher: `hashes` and `mists` print what they make of the examples in the standards, then of texts of every
length. What is expected was made by Python's `hashlib` and `cryptography`, not by InvisOS, so never renew that part of it from our own output.

## Adding a screen test

`tests/screen/NAME.script` says what happens at the keyboard and the pointer, and when: `wait 100`, `type ls\n`, `move 10 -5`,
`press 1`, `release 1`, `wheel 3`, `hold 17` and `let 17` for a key by its number, and `picture NAME`. Times are in milliseconds of the deterministic machine, in which an instruction
takes 100 ns. A first line `# screen 1024x768` sets the size, which is 480 × 270 otherwise. Programs in `tests/screen/NAME/` become
`/test/FILE`, and the expected pictures are there too, as PNG files. `NAME.expected` is the console's output.

With a line `# sound` the machine has a sound card. With a line `# disk` the machine boots from a disk to a root shell, with `# accounts` as well to the login, and what is in `NAME/files/` is
`/test/files/FILE`. `closing` closes the desktop's windows in every way, `scrolling` turns the wheel in `conjure`, `looking` does in the file window, `reading` reads saved pages in the browser, `asking` fills in forms there, `gossip` reads news in `tidings`, `coven` chats and `raven` reads mail with a server in the same machine, `familiar`, which answers by a script, `tabs` has several pages come at the same time from a slow server, `keepsakes` saves files, marks pages and looks at the history, `portraits` shows pictures, `styles` pages with style sheets, `columns` a page with columns and text beside pictures, and `revels` plays both games, `volume` turns the sound down and off, `player` uses `dirge`, `listening` uses `elegy`, `guises` changes the settings, `places` tries what the desktop does with windows, `burying` throws files away, copies, searches and brings them back in the file window, `pulling` drags them from window to window, `figures`, `scribbles` and `easel` use its tools, `unearthed` starts a program from `packages/` by the menu, and `composer` writes a song with `requiem` and `ivory`. `stretch` draws pictures in other sizes. `pastimes` plays the quiet games and `digging` digs a level, `tied` and `rivals` play `serpent` and `regicide` for two, `race` drives a hearse, and `statues` turns models in `effigy`. They use `seance calm`, as fog would be in the pictures.

`scripts/picture.py --save TAKEN.ppm EXPECTED.png` makes a picture the expected one. Look at it first. `scripts/virtualbox_test.py` runs
the test `draw` in VirtualBox too, and its screen must show the same pixels.

## Adding a disk test {#disk-tests}

Make a directory `tests/disk/NAME/` with `1.input`, `2.input` and so on. The test script installs
InvisOS on a new disk and boots from it once for each, typing it at the console. `NAME.expected`
holds the output of all the boots. There is always a second disk, of 256 blocks, with nothing on
it. These files in the directory are optional:

| File | Meaning |
| --- | --- |
| `PROGRAM.iasm` | Linked with the library and installed as `/test/PROGRAM` |
| `files/FILE` | Installed as it is, as `/test/files/FILE` |
| `modules/NAME.veil` | A kernel module, installed unlinked as `/test/modules/NAME` |
| `blocks` | The size of disk 0 in blocks; 16384 if there is no such file |
| `accounts` | Boot to the first-boot questions and `login`. Without it there is a root shell at once |
| `sources` | The source of the programs and modules is on the disk too, in `/src` |
| `again` | Install InvisOS again before every boot but the first, as an update does |
| `everywhere` | Also stop the first session after every possible number of disk writes. What the file holds is typed at the next boot, and must lead to `echo alive` |

After each boot, `scripts/check_disk.py` checks the disk. It is written apart from the kernel and
`fsck`, with its own copy of the layout, so that one mistake can't hide in both. The whole test
runs twice, and must leave two identical disks.

| Test | What it proves |
| --- | --- |
| `reboot` | Files survive a reboot with the same contents |
| `full` | A full disk gives `ENOSPC`, loses nothing, and works again after a file is removed |
| `stop` | The machine can stop after any disk write: the disk is safe, boots, and is repaired |
| `calls` | About 200 checks of the file and memory calls and their errors |
| `mount` | A second disk: `mkfs`, mounting, and what isn't allowed |
| `repair` | `fsck` finds and repairs damage |
| `users` | About 160 checks of what root and an ordinary user may do with files and processes |
| `accounts` | Logging in and out, `su`, `passwd`, `adduser`, restarting, and what is refused |
| `setup` | The first boot's questions, stopped after any disk write: the next boot asks again or lets you log in |
| `sayings` | The shell: words, quotes, patterns, conditions, loops, jobs, scripts, and what it remembers after a restart |
| `tools` | `grep`, `find`, `sort`, `diff`, `tar`, `gzip` and the others, with mistakes too. One archive was made by GNU `tar` and `gzip`, and one tries to put files outside the directory |
| `caskets` | Archives made by Python taken out with `casket`: names that lead outside, links, long names, and broken ones |
| `guises` | Settings changed from a shell, for one user and for the whole machine, `su -c`, and dates in other zones |
| `rebuild` | InvisOS makes all its programs again, the same as the Rust tools; what `asm` and `ld` say about mistakes |
| `signatures` | Long numbers, key exchanges and signatures, right and wrong: 697 cases that `scripts/signatures.py` made with OpenSSL |
| `certificates` | 257 chains of certificates that `scripts/certificates.py` made or took from real web sites: the good ones pass, and the others are refused for the right reason. An update keeps the authorities that root added |
| `conversations` | 210 TLS conversations, recorded with OpenSSL or made by `scripts/conversations.py`: the good ones work, those that break a rule are refused for the right reason, and InvisOS sends exactly the bytes it should |
| `errands` | Fetching pages from a web server inside InvisOS, whose answers are right, odd or broken; forms and cookies; where links lead; and `get` |
| `abodes` | 730 addresses, right and wrong ones, are read and written as Python's `ipaddress` does |
| `crumbs` | 901 visits to made-up sites: we send the same cookies as Chromium |
| `knells` | WAV files of every kind become exactly the files that `scripts/knells.py` has worked out |
| `likenesses` | 218 PNG, JPEG and GIF pictures of every kind give the same pixels as Pillow or Chromium, and 800 damaged ones stop nothing |
| `palls` | 120 random pages with style sheets: every element looks as Chromium says it should |
| `hems` | 200 random pages of boxes in boxes, with margins, widths and floats: where each picture is, against Chromium. 187 pages are right within two pixels, and the expected output lists what differs in the others |
| `missives` | `raven show` with letters that Python wrote, of which it must read the same, and with odd and broken ones. `scripts/missives.py` makes them |
| `hours` | `curfew` and a time server that answers well, late, twice, wrongly or not at all; three that don't agree; and what `/etc/curfew` says |
| `lessons` | The course `apprentice` from `packages/`: every answer is right, no lesson is solved before it begins, and the questions it asks |
| `relics` | `relic` with a server in the same machine: adding, renewing, dropping, files of others, 28 lists that are forged or make no sense, and files that are missing, cut off or changed. `scripts/reliquary.py --tests` makes them |
| `reburial` | A relic is added, renewed and dropped, and the machine stopped after every disk write; adding it again must make it whole each time |
| `tidings` | Feeds in RSS 0.9 to 2.0 and Atom, with odd dates, letters, tags within tags and ends that are missing; pages that name a feed or don't; a server that never answers |
| `skeletons` | Reading untidy web pages gives the same trees as `html5lib`, whole or byte by byte, and no damaged page stops it |
| `veil` | What the compiler says about 38 mistakes; `veil` and `unveil`; a program typed in `conjure`, compiled and run |
| `drivers` | Loading and unloading kernel modules, at boot too; a device whose users wait; modules that must be refused |
| `together` | Four processes use the disk at once |
| `threads` | Threads use files at once, close them under each other, and end in the middle |

## Adding a debugger test

Put the commands in `tests/debugger/NAME.commands`, where `NAME` is an acceptance program, and
the exact output in `NAME.session`. A file `NAME.reveal` holds the expected output of
`--reveal`. Produce it with the tool, then read it carefully before committing, because the
test can only tell you that something changed, not whether it was right to begin with.

## Phase acceptance

Every phase in the [roadmap](#roadmap) ends with a **Done when** test. A box is ticked only
when the work is finished and its test passes.
