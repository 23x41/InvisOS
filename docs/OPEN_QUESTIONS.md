# Open questions

Gaps or conflicts in `PLAN.md`. **A recommendation is only a proposal until
a "Decided" line follows it.** They assume the three-character alphabet and four-character groups
of `PLAN.md` section 16. When one is settled, add a line: `**Decided (date):** ...`.

## Settle before Phase 0 code

### Q1. How does a number end?
Section 2 ends a number with a terminator group. If digit groups can take all
81 values, no value is left for the terminator.
**Recommend:** a digit group holds three base-3 digits (values 0-26, first
character `<`), and `>>>>` (80) is the terminator. A 64-bit number then takes up
to 14 digit groups. A terminator with no digits means 0.

**Decided (2026-12-13):** as recommended.

### Q2. How are operands encoded?
The plan fixes opcodes at one or two groups but does not say how an instruction
names its registers.
**Recommend:** one group per register operand, values 0-31 for R0-R31; anything
else is an illegal instruction. Immediates use the literal prefix opcode, which
also needs a slot in the table.

**Decided (2026-12-13):** as recommended.

### Q3. What does the VM execute from memory?
Each character is 3 bytes in UTF-8, so a group takes 12 bytes. The plan does not
say whether the program counter walks UTF-8 text or a decoded form.
**Recommend:** the loader decodes each group to one byte (0-80) and the PC
counts those bytes. Files stay invisible; memory stays compact and addressable.

**Decided (2026-12-13):** as recommended.

### Q4. How are labels and strings encoded?
Variable-length labels change size as the linker fills them in. Strings hold 8-bit
values, but one group has only 81 values.
**Recommend:** pad every label to a fixed 11 digit groups, enough for a 48-bit
address. Store each string byte as two Q1 digit groups, after a length.

**Decided (2026-12-13):** as recommended.

### Q5. What happens to stray characters?
Section 2 ignores any other code point. But losing one invisible character shifts
every later group.
**Recommend:** ignore other code points in source, as planned, but reject any file
whose count of the three is not a multiple of four. Give images a header with a
length and checksum.

**Decided (2026-12-13):** as recommended.

### Q6. Is SYSCALL privileged?
Section 7 calls it a privileged opcode, and section 3 says those trap outside
kernel mode. User programs must be able to run it.
**Recommend:** SYSCALL is unprivileged and enters the kernel; SYSRET is privileged.

**Decided (2026-12-13):** as recommended.

### Q7. Who does the work: opcodes or the kernel?
SPAWN, ALLOCATE_PHYS, READ_BLOCK and others are opcodes, yet sections 5-9 give
those jobs to the kernel and drivers. Doing both leaves two owners of the state.
**Recommend:** these opcodes are small hardware primitives and all policy lives in
the kernel. Decide each one while filling in `opcodes.yaml`, and mark unused
slots reserved so that they trap as illegal.

**Decided (2026-12-13):** as recommended.

### Q8. Which files may be visible? (Phase 0)
Section 4 says only the VM may use visible source, but section 13 stores visible
assembly in git, and the assembler, linker and debugger need a host language.
**Recommend:** host tools are visible Rust, and `.iasm` is the development form of
each `.i` file. Everything that runs on the VM is loaded from `.i`.

**Decided (2026-12-13):** in the end, no code is visible. Host tools and the VM start in
Rust and are then rewritten in the invisible language (`PLAN.md` section 15). The role
of `.iasm` after that is Q14.

## Settle before the phase that needs them

### Q9. How does the disk driver load? (Phase 3)
Section 9 makes every driver a loadable module, but the disk driver is needed to
read modules from disk.
**Recommend:** link the disk, console and timer drivers into the kernel image, and
load later drivers as modules.
**Decided (2026-12-16):** as recommended.

### Q10. What does "multi-user" include? (Phase 4)
Section 14 requires a multi-user shell, but the plan has no users, passwords, file
ownership or permissions.
**Recommend:** reserve uid, gid and mode fields in the inode format in Phase 3, then
add login in Phase 4.

**Decided (2026-12-16):** classic Unix users: user and group ids, checked file permissions,
login with hashed passwords in `/etc`, root, and programs such as `login`, `su`, `passwd`,
`chmod` and `chown`. There is one console, so one person at a time.

### Q11. How does the system recompile its own utilities? (Phase 4)
Section 14 requires it, but the assembler is a host program.
**Recommend:** a small assembler in the invisible language as a Phase 4 item.

**Decided (2026-12-13):** required. All tools are rewritten in the invisible language
(`PLAN.md` section 15, Phase 5).

### Q12. What are the ~80 system calls? (Phase 2)
Section 7 names about 20.
**Recommend:** put numbers, arguments and errors in a `syscalls.yaml`, handled the
same way as `opcodes.yaml`, starting with the named calls. InvisOS numbers them itself,
grouped by kind (process, file, memory, time, signals, InvisOS), and lists all of them
now. Calls not built yet fail with `ENOSYS`. A call returns its result in `r0`, or minus a
Unix errno value on failure.

**Decided (2026-12-16):** as recommended.

### Q13. Where exactly does the kernel half start? (Phase 1)
The plan gives a 48-bit space with the kernel in the top half, but does not say
what the upper 16 bits of a pointer must be.
**Recommend:** they must be zero. User space is below `0x8000_0000_0000` and the
kernel is at or above it.

**Decided (2026-12-13):** as recommended.

### Q16. How are a program's registers saved when a trap interrupts it? (Phase 1)
`CONTEXT_SAVE` needs a register to hold the block's address, but at that moment every
register still belongs to the interrupted program.
**Recommend:** on a trap or interrupt the VM itself saves all registers to the context
block named by a control register, then switches to the kernel stack. `CONTEXT_SAVE` is
then only for switches that the kernel starts itself.

**Decided (2026-12-13):** as recommended.

### Q17. How does the kernel reach its own memory? (Phase 1)
Q13 puts the kernel at or above `0x8000_0000_0000` but does not say how those addresses
are translated.
**Recommend:** a fixed window. In kernel mode, address `0x8000_0000_0000 + P` is
physical address P, without a page table. Page tables cover only user space, so no boot
page tables are needed and the kernel reaches every frame directly.

**Decided (2026-12-15):** as recommended.

### Q18. What happens when the kernel itself traps? (Phase 1)
Q16 saves a user program's registers on a trap, but a second trap inside the kernel
would overwrite them.
**Recommend:** a trap in kernel mode stops the machine with its message, as in Phase 0.
Interrupts are delivered only in user mode, so they wait while the kernel runs.

**Decided (2026-12-15):** as recommended.

### Q19. How do user programs reach the kernel before there is a file system? (Phase 1)
**Recommend:** boot modules. `invis-vm kernel.i prog.i ...` loads the kernel image and
places the invisible text of each further file in memory, with a table that lists them.
The kernel decodes each one with `LOAD_MODULE`. Programs are linked to user addresses
with a new `invis-ld --base` option.

**Decided (2026-12-15):** as recommended.

### Q20. Which system calls does Phase 1 have? (Phase 1)
The Phase 1 tests need user programs that print, exit and fork, but Q12 belongs to
Phase 2.
**Recommend:** a few provisional calls (write a byte, exit, fork, get the process id),
marked as provisional in `docs/ISA.md`. Phase 2 replaces their numbers with the table
from Q12.

**Decided (2026-12-15):** as recommended.

### Q21. Where does `exec` find programs before there is a file system? (Phase 2)
`/sbin/init` and the shell need `exec`, but the file system is Phase 3.
**Recommend:** named boot modules. `invis-vm kernel.i /sbin/init=init.i /bin/sh=sh.i ...`
gives each module a path; the kernel keeps them as a read-only list that `exec` searches.
Phase 3 puts them on the real file system instead.

**Decided (2026-12-16):** as recommended.

### Q22. How does the Phase 2 console driver fit in? (Phase 2)
Section 9 loads drivers dynamically, but loading modules is Phase 4.
**Recommend:** the driver's source lives in `drivers/` and is linked into the kernel until
Phase 4. The VM raises a console interrupt (IRQ 1) when input is waiting, so a process
reading the console sleeps instead of spinning. Ctrl-C sends `SIGINT`.

**Decided (2026-12-16):** as recommended.

### Q23. How much of Unix signals does Phase 2 build? (Phase 2)
**Recommend:** programs can install handlers. The kernel builds a frame on the user stack
and `sigreturn` resumes the program. About ten signals, with Unix default actions.

**Decided (2026-12-16):** as recommended.

### Q24. What happens while a program waits for the disk? (Phase 3)
All processes share one kernel stack, and a call that must wait runs again from the start.
That is unsafe for a file change that is half done.
**Recommend:** give each process its own kernel stack, so a call can sleep in the middle
and carry on while other programs run. The file system uses locks. The alternative, the
whole system waiting for each disk operation, is simpler but freezes every program.
**Decided (2026-12-16):** as recommended.

### Q25. When do file changes reach the disk? (Phase 3)
**Recommend:** before the call returns, in an order where a sudden stop can at worst leave
unused space marked as used, which `fsck` can repair. Journaling stays optional (Phase 4).
Writing later in batches is faster, but a sudden stop could damage the file system.
**Decided (2026-12-16):** as recommended.

### Q26. What creates and checks disk images? (Phase 3)
**Recommend:** InvisOS itself, with invisible `mkfs` and `fsck` programs: it boots from boot
modules once, formats the disk and copies its programs there. A small Python script checks
images independently, for tests only. A Rust tool would be one more to rewrite in Phase 5.
**Decided (2026-12-16):** as recommended.

### Q27. How are the first accounts made? (Phase 4)
**Recommend:** the first boot asks for a root password and for a first user's name and
password, so that there is never a default password. Automated tests supply the answers.

**Decided (2026-12-16):** as recommended.

### Q28. In what order is Phase 4 built? (Phase 4)
**Recommend:** users and login, then the assembler that runs inside InvisOS, which together
meet the last success criteria of `PLAN.md` section 14. Then processes, modules, networking
and the compiler.

**Decided (2026-12-16):** as recommended.

### Q29. How far does networking go? (Phase 4)
The plan has a stub network driver, "with a simple TCP/IP stack later".
**Recommend:** a virtual network card, then ARP, IP, ping, UDP and TCP with sockets, between
InvisOS machines on one computer only.

**Decided (2026-12-16):** further than recommended: the VM also passes traffic on to the real
network, with DNS and a small download program.

### Q30. Which language does the compiler accept? (Phase 4)
Section 10 allows a subset of C or a custom systems language.
**Recommend:** a subset of C.

**Decided (2026-12-16):** a custom language, Veil, as `docs/LANGUAGE.md` describes it. Its source is
invisible from the first day. For code in Veil that settles Q14 as well: the `.veil` file, with names and
comments, is the only source, and `conjure` shows and saves it.

### Q31. What comes after the first network? (Phase 4)
**Decided (2026-12-16):** three parts, in this order:

1. **Automatic networking.** `make run` is online without a flag or files to write, and starts normally
   without `passt` or a connection.
2. **Veil**, the compiler.
3. **HTTPS, written in Veil**: TLS 1.3 with certificate checks, so that `get https://...` works.

### Q32. How does InvisOS get to VirtualBox, a desktop, and more Veil? (Phase 4)
**Decided (2026-12-16):** as `docs/GHOST.md` describes it, before HTTPS:

1. It boots directly, without Linux: the Rust VM gets a second host with drivers for VirtualBox's hardware. That
   host is replaced when the VM itself is (Phase 5).
2. Everything new is written in Veil. Old assembly moves to Veil after the desktop, a piece at a time.
3. The desktop runs in VirtualBox only. On Linux the VM just saves the screen as a picture, for tests.

### Q33. How is HTTPS built? (Phase 4)
**Recommend:** as `docs/HTTPS.md` describes it: one modern set of ciphers, Mozilla's list of authorities in
`/etc/trust`, TLS as a library in Veil, `get` follows redirects, and the checks can't be switched off.

**Decided (2026-12-17):** as recommended.

### Q34. How does one browse the web in InvisOS? (Phase 4)
**Recommend:** as `docs/MEDIUM.md` describes it: `medium`, a browser for reading, in a window of the desktop and in
Veil, with text, links, forms, pictures and some CSS, but without JavaScript.

**Decided (2026-12-17):** as recommended.

### Q35. What does the tool for all work on the network do? (Phase 4)
**Recommend:** one program, `ouija`, in Veil, beside the small `nc`: `call` and `listen` (TCP and UDP, a timeout, several
clients, bytes as numbers), `knock` (which ports are open), `relay`, `serve` (files for web browsers) and `trace` (the way to a
machine, which needs the kernel). It doesn't run programs for who connects, since that would be a shell without a password.

**Decided (2026-12-18):** as recommended: first everything but `trace`, then `trace`.

### Q36. Can InvisOS run other operating systems? (Phase 4)
The plan for that is in the PWNY project (`PLANHYPER.md`): each of the owner's three systems runs the other two.
**Recommend:** as a new device of the machine, `DMA_SETUP 5` in `docs/ISA.md`. `crates/invis-box` does what only the PC's processor
can, with AMD-V, so it is a piece of Rust that is temporary like the rest. All the devices of the virtual PCs are in Veil, in a
program. The other way would be an x86 emulator in Veil, which is far too slow.

**Decided (2026-12-22):** as recommended: Rust for the processor, Veil for the devices.

### Q37. What comes next: sound, games, programs? (Phase 4)
The owner asked for a long plan of improvements: what games need, sound, music, games, a better shell, desktop programs, the internet,
packages, a stronger kernel, and more hardware.
**Recommend:** sound and games first. The display learns to stretch pictures, the keyboard tells when keys go down and up, and Veil gets real
numbers. The desktop, games and live sound are for VirtualBox; on Linux sound goes to a file, for tests. Everything inside InvisOS is
in Veil; Rust only where the machine needs a device. Programs that sound together are mixed by the kernel's driver, in the card's interrupt, so
that no program has to run in time for it.

**Decided (2026-12-22):** as recommended, parts 1 to 10 of that plan. The last part, a translator to machine code, is Phase 5 and waits.

### Q38. Where do more programs come from? (Phase 4)
Part 8 of the plan in Q37 says: a package manager with signed packages and a list hosted on GitHub.
**Built so (2027-01-01):** `relic` fetches from `reliquary/` in the repository, branch `main`, so publishing is a commit. One list names every file with its
SHA-256 and is signed by one key (ECDSA on P-256, which InvisOS can check already). The private key is only on the owner's computer. Packages
don't depend on each other, because programs have the library in them, and there is no expiry date: a list that is withheld isn't noticed.

### Q39. How does InvisOS renew itself? (Phase 4)
Part 8 of the plan in Q37 also says: safe system updates that keep the old kernel, so that a bad one can be undone. On Linux `git pull` and `make run`
do that, and InvisOS can't see its kernel. In VirtualBox the kernel is on a boot disk.
**Decided (2027-01-01):** InvisOS sees the boot disk, which has places for two kernels, and goes back to the old one by itself if the new one doesn't start.
**Built so:** `rebirth` fetches a release from `rebirth/` in the repository, signed with the key of Q38. Programs and kernel belong together, so the old files are
kept too, and both come back together. Files are only changed by the old `rebirth`, started in the place of init while nothing else runs. The
machine itself, `invis-box`, isn't renewed: a bad one couldn't be undone. A release that needs a newer one says so, and then a new `InvisOS.ova` is needed.

### Q14. What happens to visible `.iasm` once everything is invisible? (Phase 5)
People need some readable view to edit, but if `.iasm` stays the form they write, the
real source is still visible. Disassembling `.i` alone loses label names and comments.
**Recommend:** `.i` becomes the only stored source, with names and comments encoded in
it using the same three characters. The editor shows a readable view and saves only `.i`.

### Q15. How does the translated VM reach the screen, keyboard and disk? (Phase 5)
Invisible programs can only use opcodes, but a VM running directly on a processor must
call Linux or drive real hardware.
**Recommend:** the translator maps the I/O opcodes to a small fixed set of native
routines that it generates itself, so no handwritten machine code is needed.
