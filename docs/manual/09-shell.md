# The shell and programs {#shell}

InvisOS boots from a disk to a shell. Everything in this chapter is invisible code: the
shell, init, the utilities and the library they share.

## Booting

```sh
make run
```

This links the kernel, and each program in `userspace/bin` and `userspace/sbin` with the
library, then boots from the disk image `images/invisos.img`. `userspace/bin/sh.veil` becomes
`/bin/sh`, and so on. Ctrl-] stops the VM at any time, which is safe for the disk.

The first time, there is no image. The script makes an empty one of 128 MiB, and InvisOS installs
itself: it boots with the programs as boot modules and `/sbin/install` as its init, which runs
`mkfs`, mounts the disk and copies the programs, and their source to `/src`. When either has
changed, the next `make run` installs the new ones. **Your own files stay**, but changes that you
made in `/src`, `/bin` or `/sbin` are then replaced. To start afresh, delete the image.

`INVISOS_DISK=FILE make run` uses another image. `scripts/boot.sh` takes more: `--disk FILE` for a
second disk, and `NAME=FILE` for a boot module, which appears as `/boot/NAME`.

`/sbin/init` starts first, with the console as its input and output. It runs `fsck -r` on the
root file system, which is silent if nothing is wrong. If there are no accounts yet, it runs
`/sbin/setup`, which asks for them. Then it runs `/sbin/login`, and again each time someone logs
out. On a machine with a screen it runs [the desktop's](#desktop) login instead. Before that it ends every program that user left running, so that none can read what the
next one types.

Root stops the machine with `halt`. In a scripted run, init ends at the end of the input; then no
process is left and the kernel stops the machine.

Without a disk there are no accounts, and init starts a root shell. A boot module named `single`
asks for the same with a disk, for repairs, or if root's password is lost:

```sh
scripts/boot.sh single=/dev/null
```

This is no hole in the system: whoever can start the VM can also read the disk image.

This session is the test `tests/session/tour.input`, typed line by line. It runs without a disk,
from boot modules only:

```text
{{file:tests/session/tour.expected}}
```

## Typing

The console driver edits a line until Enter, echoing as you type. The shell takes the keys
itself while it reads a line (`ioctl SET_RAW`), so that it can offer more; every other
program gets the driver's own editing.

| Key | The driver | The shell as well |
| --- | --- | --- |
| Enter | Passes the line on | |
| Backspace | Rubs out the character before the cursor | Delete rubs out the one under it |
| Ctrl-U | Rubs out the line | Ctrl-K to the end, Ctrl-W the word before |
| Ctrl-C | Throws the line away and sends `SIGINT` to the program in the foreground | Throws the line away |
| Ctrl-D | On an empty line, the end of input; otherwise passes on what is typed so far | On an empty line, the end of input |
| Arrow keys and other escape sequences | Dropped | Left and right move, up and down fetch the lines typed before |
| Ctrl-A, Ctrl-E, Home, End | Dropped | To the start, to the end |
| Ctrl-B, Ctrl-F, Ctrl-P, Ctrl-N | Dropped | Left, right, back, forward |
| Ctrl-R | Dropped | Looks back for a line with what you type in it; Enter runs it |
| Tab | A tab character | Finishes a command or a file name, or shows what would fit |
| Ctrl-L | Dropped | Clears the screen |

The lines you type are kept in `$HOME/.history`, 64 of them, and are there again at the next
login. What you type while a command runs is shown by the driver, and the shell shows it
again when it reads it.

## The shell

A line is words with blanks between them. `|` joins commands into a pipeline, where each
one's output goes into the next one's input. A command without a `/` is looked for in
`/bin` and then in `/sbin`. `#` begins a comment, to the end of the line.

### Words

| Written | What it means |
| --- | --- |
| `'TEXT'` | The text as it is: nothing in it is expanded |
| `"TEXT"` | Variables and `$(...)` are expanded in it, but patterns are not, and blanks don't cut it into words |
| `\c` | The character c itself |
| `$NAME`, `${NAME}` | A variable, or nothing if there is none |
| `$?` | The status of the last pipeline, `$$` the shell's process, `$#` how many words it was given |
| `$0`, `$1` ... `$9`, `$*`, `$@` | The name of the script and the words after it |
| `$(COMMAND)` | What the command writes, without the newlines at its end |
| `$((1 + 2 * X))` | What the numbers come to: `+ - * / %`, `< <= > >= == !=`, `&& \|\| !`, brackets, `0x` numbers and variables |
| `*`, `?`, `[abc]`, `[a-z]`, `[!abc]` | A pattern: it becomes the names of the files it fits, in order, or stays as it is if it fits none |
| `~` | At the start of a word, your home directory |
| `NAME=VALUE` | Before a command, a variable of the shell. `export NAME` gives it to commands too |

### What a line can say

| Written | What it does |
| --- | --- |
| `A ; B`, two lines | One after the other |
| `A & ` | A in the background: the shell says `[1] PID` and goes on |
| `A && B`, `A \|\| B` | B only if A ended with status 0, or only if it didn't |
| `A \| B` | A pipeline |
| `(A; B)` | In a shell of its own, so that `cd` and variables in it change nothing outside |
| `if LIST; then LIST; elif LIST; then LIST; else LIST; fi` | The first list whose status is 0 decides |
| `while LIST; do LIST; done`, `until ...` | Repeats while the status is 0, or while it isn't |
| `for NAME in WORD...; do LIST; done` | Once for each word; without `in`, once for each word the shell was given |

A line that isn't finished is asked for again with `> `: a quote that isn't closed, a `\` at
the end, a `|`, `&&` or `||` with nothing after it, or a condition or loop that hasn't ended.

### Where a command reads and writes

- `< FILE` makes a command read the file instead of the console.
- `> FILE` puts its output in the file, which is made, or emptied first if it exists.
- `>> FILE` adds its output to the end of the file.
- `N> FILE`, `N< FILE`, `N>> FILE` do the same for descriptor N, so `2> /tmp/said` keeps what a
  command complains about.
- `N>&M` sends descriptor N where M goes, so `2>&1` puts the complaints in the pipeline, and
  `N>&-` closes it.

### What the shell does itself

| Command | What it does |
| --- | --- |
| `cd [DIRECTORY]` | Changes the working directory, to `$HOME` if it is left out, and sets `PWD` |
| `exit [N]` | Ends the shell with status N, or `$?`. Ctrl-D does the same, and the shell prints `exit` |
| `export [NAME[=VALUE]...]` | Gives variables to commands as well; without a name it lists them |
| `unset NAME...` | Forgets variables |
| `set [--] [WORD...]` | The words that `$1` and the others say; without words it lists the variables |
| `shift [N]` | Drops the first of those words |
| `read NAME...` | Reads a line and cuts it at blanks into the variables; the last takes the rest |
| `. FILE`, `source FILE` | Reads a file as if it were typed |
| `test ...`, `[ ... ]` | A condition: see below |
| `jobs`, `fg [N]`, `wait` | The jobs in the background, one back into the foreground, and waiting for them all |
| `help` | A short list of all this |
| `:` | Does nothing, with status 0 |

`test` and `[` give status 0 if what they say holds: `-e -f -d -b -c -L -s` about a file,
`-r -w -x` about what this user may do with it, `-z -n` about a text, `=` `!=` between two
texts, `-eq -ne -lt -le -gt -ge` between two numbers, `-nt -ot` between the times of two
files, `!` for the opposite, and `-a` and `-o` between two of these.

### Scripts

`sh FILE [WORD...]` reads a file of commands, with the words as `$1` and so on and the file
as `$0`; `sh -c 'COMMANDS' [NAME [WORD...]]` reads one line of them. A script ends with `exit
N` or at its end, and its status is that of the last command. `. FILE` reads a file in the
shell itself, so that what it changes stays. InvisOS has no `#!` line: a script is run by
naming the shell, and a first line of `#...` is only a comment.

### Jobs, and the status

- `$?`, as a word, becomes the status of the last pipeline: the exit status of its last
  command, or 128 plus the signal that ended it. So 130 means Ctrl-C.
- A missing command gives 127, and one that isn't a program 126.
- Each pipeline gets a process group of its own, which the shell makes the console's
  foreground group while it runs. So Ctrl-C ends the pipeline and not the shell, which
  ignores it.
- A pipeline with `&` at the end runs in the background, in a group of its own, and does not
  get the console. The shell says `[N] PID`, `jobs` lists what is still running, `fg [N]`
  waits for one in the foreground, and `wait` for all of them. Before each prompt the shell
  says which have ended. The kernel has no signal that stops a process, so there is no Ctrl-Z
  and no `bg`.

This is the test `tests/disk/sayings/`, which shows most of it:

```text
{{file:tests/disk/sayings.expected}}
```

## Users {#users}

There is one console, so one person uses InvisOS at a time, but each has an account. These files
hold them, a line for each, as on Unix:

| File | A line | Who may read it |
| --- | --- | --- |
| `/etc/passwd` | `NAME:x:USER:GROUP:ABOUT:HOME:SHELL` | Everyone |
| `/etc/group` | `NAME:x:GROUP:MEMBER,MEMBER...` | Everyone |
| `/etc/shadow` | `NAME:COUNT$SALT$HASH` | Root |

Passwords are never stored. `/etc/shadow` has what PBKDF2 with HMAC-SHA-512 makes of a password and
16 random bytes, the *salt*. It is computed in invisible code (`password.veil` and `digest.veil` in `userspace/lib/`), and
gives the same as any other implementation. It repeats the hash 1000 times, which takes up to a
second on this VM. That is far fewer than is advised for real systems, so don't use a
password here that you use anywhere else. The count is stored with each password, so that it can
go up later.

Programs change these files by writing a new one and renaming it, so a sudden stop leaves the old
file or the new one. `NAME.new` also keeps two programs from doing it at once; init removes what is
left of one.

`su` and `passwd` belong to root and have the mode `MODE_SET_USER`, shown by `ls -l` as an `s`: they
run as root, whoever starts them, and decide themselves what they do for whom.

This is the test `tests/disk/accounts/`:

```text
{{file:tests/disk/accounts.expected}}
```

## Files

Files written in one session are there in the next. This is the test `tests/disk/reboot/`, which
boots three times from one disk:

```text
{{file:tests/disk/reboot.expected}}
```

A new disk has these directories. `install` makes them.

| Directory | What is in it |
| --- | --- |
| `/bin`, `/sbin` | Programs for everyone, and for running the system |
| `/dev` | Device nodes |
| `/home`, `/root` | Home directories, which only their owners can open; root's is `/root` |
| `/tmp` | Temporary files. Everyone can make them, and remove only their own |
| `/etc` | The accounts |
| `/mnt` | Nothing: a place to mount a second disk |
| `/lib/modules` | Kernel modules. There are three: `zero`, the driver of `/dev/zero`, `card`, that of the network card, and `vessel`, that of [guests](#guests) |
| `/lib/songs`, `/lib/man` | Songs, and the pages that `man` shows |
| `/etc/modules` | The modules to load at each boot, one name on a line. You make it yourself; lines that start with `#` are skipped |
| `/etc/trust` | The authorities whose certificates count, for `https` addresses. To add one, as root: `cat mine.pem >> /etc/trust`. An update keeps what is at the end |
| `/etc/network` | The machine's address, its gateway and its name server, if it shouldn't ask the network for them: see [Networking](#networking). You make it yourself |
| `/etc/ward` | The rules of [the firewall](#ward), which `ward` writes |
| `/etc/reliquary` | Where `relic` gets programs, if not from the repository: see [Relics](#relics). You make it yourself |
| `/lib/relics`, `/lib/menu` | What `relic` put in, and the lines that programs add to the desktop's menu |
| `/etc/rebirth` | The same for `rebirth` and [new versions of InvisOS](#rebirth). You make it yourself |
| `/lib/rebirth` | Which version this is, and the old files while they can come back |
| `/etc/curfew` | The time servers to ask, or `never`: see [The right time](#curfew). You make it yourself |
| `/src` | The source of the programs, their library and the modules, laid out as in the repository |

To use a second disk, give the VM one of whole 4096-byte blocks, then, as root, make a file
system and attach it:

```sh
truncate -s 8M /tmp/second.img
scripts/boot.sh --disk /tmp/second.img
```

```text
$ mkfs /dev/disk1
$ mount /dev/disk1 /mnt
$ cp /bin/sh /mnt
$ umount /mnt
```

## A larger disk {#larger}

`df` says how full the disk is. To make the one that InvisOS boots from larger, type `halt` and then, on Linux:

```sh
make enlarge
make enlarge SIZE=1G
```

The size is that of the whole disk: 256 MiB if you give none, and at most 2 GiB. **Every file, account and
setting stays.** `make run` and `make virtualbox` then use the larger disk. The script lets InvisOS enlarge a copy,
compares every file, and only then puts the copy in the place of `images/invisos.img`. The old disk stays beside
it as `invisos.img.before`, until you delete it or enlarge the disk again.

The work is done by `/sbin/enlarge`, which you can also use yourself for a second disk. Stop the machine, make the image larger
with `truncate -s 64M /tmp/second.img`, start again, and then, as root:

```text
$ fsck -r /dev/disk1
$ enlarge /dev/disk1
$ mount /dev/disk1 /mnt
```

If the machine stops halfway, run `enlarge` again. A disk can't be made smaller.

## Networking {#networking}

`make run` starts a machine that is online. At each boot init loads the driver if there is a network card, and
asks the network for an address, a gateway and a name server, with DHCP. So this works at once:

```text
$ net
network card, address 10.0.2.15/24, gateway 10.0.2.2, name server 10.0.2.3
$ ping -n 1 1.1.1.1
$ lookup example.com
$ get http://example.com/
```

It needs `passt`, a program for Linux that passes on what the machine sends (question 29). Install it once; on
Debian or Kali: `sudo apt install passt`. Without it, or with `scripts/boot.sh --offline`, the machine starts without a
network card. Without a connection it starts normally too, but nothing answers.

With `get https://example.com/` the page comes encrypted, and only if the server proves who it is: its certificate must be good
today, for that name, and lead to an authority in `/etc/trust`. Otherwise `get` says what is wrong and downloads nothing. There is no way to switch this off. Servers
need TLS 1.3, which nearly all sites have. This cryptography was written for InvisOS and no expert has examined it, so use it to
read pages, not for secrets that matter. `ping`, `nc` and `http` addresses are never encrypted.

InvisOS can open connections to other
machines, but none can connect to it, and it can't reach services that listen only on your own computer.
`10.0.2.2` doesn't answer pings. The name server is the one that your computer uses, so its address differs.

If no DHCP server answers within two seconds, `net` says so and the boot goes on. `net auto` asks again. An address
is kept until the machine stops: InvisOS doesn't renew it, which `passt` never asks for.

### IPv6 {#six}

If there is a router for IPv6, as there is when your computer has it, `net` shows a second address after a moment:

```text
$ net
network card, address 10.0.2.15/24, gateway 10.0.2.2, name server 10.0.2.3
IPv6 address 2001:db8:1:2:cc43:415b:5c3d:6f85/64, router fe80::9, name server 2001:db8:1:2::53
```

There is nothing to set. Half of the address is random and new at each start, so sites can't recognise the machine by it; the other half is that of your network, as it is for every device there.
`get`, `medium`, `raven`, `coven`, `tidings`, `nc` and `curfew` use IPv6 where a site has it, and if it doesn't answer within three seconds, IPv4. `ping`, `lookup`, `ouija` and `ward` take
addresses of both kinds. In the address of a page one of IPv6 is in brackets: `http://[2001:db8::7]/`. Without a router there is still an address for the cable, which
begins with `fe80::`. Games for two use IPv4 only.

With IPv6 a machine often has an address that all of the internet can reach, if nothing in between says no. Behind `passt` nobody can connect to it, but elsewhere, such as in
VirtualBox with a bridge to your network, think of [the firewall](#ward).

### The firewall {#ward}

A machine in a network can be reached by the others there. That matters once a program waits for connections, such as `nc -l`, `ouija` or a game for
two. `ward on`, as root, turns away whatever this machine hasn't asked for, without a word, so that a stranger can't even tell that it is there. What you do yourself goes on as before, because answers
are always let in. It is off until you turn it on.

Rules make exceptions. In both directions the first one that fits counts:

```text
# ward on
# ward allow in tcp 7000 from 192.168.1.0/24
# ward allow in ping
# ward deny out udp 6000-6100
# ward
on, 12 turned away
1  allow in tcp 7000 from 192.168.1.0/24, used 1
2  allow in ping, used 0
3  deny out udp 6000-6100, used 0
```

`tcp`, `udp` or `ping`, the port and the address can each be left out. The port is this machine's for `in`, and the other side's for `out`. A program that isn't allowed out is told `permission denied`.
`ward drop 2` takes the second rule away.

All of it is kept in `/etc/ward`, a line for each rule, and init puts it in force before the machine has an address. To change the order, edit that file and run `ward boot`. If a line of it makes no sense, nobody is
let in until it does.

Rules are only asked about what is new: a connection that is already open goes on. Up to 32 fit. The firewall doesn't look at guests, which have their own addresses, nor at what
the machine sends to itself. For IPv6 it is the same, as in `ward allow in tcp 80 from 2001:db8:1::/48`, and without an address a rule is for both. `::/0` is everybody, also those with IPv4.

### The right time {#curfew}

A machine with a network card sets its clock by itself: init starts `curfew`, which asks time servers (SNTP) when the machine has started and
every six hours. Without an answer it tries again after half a minute, and then less and less often. `curfew` alone says how wrong the clock is:

```text
$ curfew
Thu Dec 31 22:54:15 UTC 2026
The clock is right.
```

It asks `time.cloudflare.com`, `time.google.com` and `time.nist.gov`, one after the other, until two agree, so a single wrong server does no
harm. If only one answers, it is believed. To have others asked, write up to eight names into `/etc/curfew`, or `never` to leave the clock alone. The question that is
sent says nothing about the machine, not even what time it thinks it is, but a server sees the address that it comes from.

The clock goes by whole seconds and is right to about half of one. What is set lasts until the machine stops: the PC's own clock isn't changed.

> The answers aren't signed. Who can change what your network brings can also change your clock, and with it which certificates count as
> valid. A time before 2026-12-31 is never believed.

### More programs: `relic` {#relics}

Not every program comes with InvisOS. `relic` shows what else there is, and puts it in or takes it out:

```text
# relic gather
afterlife     1                cells that live, die and leave ghosts
epigraph      1                words on a stone, other ones each time
exhume        1                shows what is really in a file, also what is invisible
# relic add exhume afterlife
exhume 1 is here now
afterlife 1 is here now
```

| Command | What it does |
| --- | --- |
| `relic` | What there is in the last list, and which versions are here |
| `relic show NAME` | Its files |
| `relic gather` | Fetches the list |
| `relic add NAME...` | Puts relics in |
| `relic renew [NAME...]` | Puts newer versions in the place of those that are here, or of all |
| `relic drop NAME...` | Takes them out, with every file |
| `relic check` | Compares each file with what it was when it was put in |

Only root may change what is here; a user can type `su -c 'relic add afterlife'`. A relic is its program in `/bin`, its page for `man`, its source in `/src/packages`,
and perhaps more files below `/lib`. One with a window adds itself to the desktop's menu.

**Why they can be trusted.** The list is signed (ECDSA on P-256), and `relic` has the public key in it. The list has the SHA-256 of every file, so
neither the server nor anybody on the way can change one. A list that is older than the last one is refused, so nobody can offer an old version again. Whoever has the private key decides what
you install, as with every such list.

Nothing is changed until all files of a relic are there and right. A file that belongs to InvisOS or to another relic is never replaced. If the machine stops in the middle, `relic check`
says what is missing, and `relic add` with the same name makes it whole. Relics don't need each other: every program has the library in it.

`/etc/reliquary` can name another place: an address, without a `/` at its end, and the public key there in hexadecimal. A directory of this machine, such as `/root/relics`, works too. [Packages](#packages) says how to make one.

### A new InvisOS, and the old one back: `rebirth` {#rebirth}

In VirtualBox, InvisOS can renew itself. As root:

```text
# rebirth gather
This is InvisOS 1, with rebirth
InvisOS 2, a better kernel
is newer: rebirth begin gets it ready.
# rebirth begin
Getting InvisOS 2 ready. This takes a minute or two.
...........................
InvisOS 2, a better kernel
is ready: 112 files and the kernel. halt -r puts it in, and rebirth undo calls it off.
# halt -r
```

| Command | What it does |
| --- | --- |
| `rebirth` | Which version this is, and the newest that it knows of |
| `rebirth gather` | Asks for the newest one |
| `rebirth begin` | Fetches what differs and gets it ready. Nothing changes yet |
| `rebirth undo` | Brings the version before this back at the next `halt -r`, or calls off one that is ready |

**If the new one is no good,** the old one comes back by itself, with all its files: when the new one stops, when it isn't up within five minutes, or when you turn the machine off before it is.
If it does start, but is too broken to log in, restart the machine and press `u` when it asks. That is possible until the next `rebirth begin`.

The power may fail at any moment: the machine carries on at its next start. Accounts, settings, relics and your files stay as they are. What you changed in `/src` is replaced, and comes back with `rebirth undo`; what you added to
`/etc/trust` stays. The disk needs room for the old files, at most 8 MiB, and the difference in size.

The list is signed with the same key as that of [`relic`](#relics), and a version older than one you have seen is refused. The program that starts InvisOS in VirtualBox, with the VM in it, isn't renewed. If a version
needs a newer one, `rebirth` says so; then get the whole `InvisOS.ova`.

With `make run`, the kernel comes from Linux: `git pull` and `make run` renew it there, and `rebirth` only says so. Starting with `make virtualbox` puts the version of your repository on the disk again.

### A cable between two machines

Two machines can be joined by a cable, which is a socket file on the host. Each needs its own disk image:

```sh
scripts/boot.sh --net /tmp/cable
INVISOS_DISK=images/two.img scripts/boot.sh --net /tmp/cable
```

Nobody gives out addresses there. On each, root chooses one, different on the two, and restarts. The 24 says
that the first 24 bits, `10.0.0`, are the same on the whole network:

```text
$ echo 10.0.0.1/24 > /etc/network
$ halt -r
```

Or, until the machine stops: `net 10.0.0.1/24`. A machine with `/etc/network` never asks for an address, so remove
the file before you use that disk with `make run` again. Then, with `10.0.0.2` on the other:

```text
$ ping -n 1 10.0.0.2
$ nc -l 2000 > /tmp/file
```

and there `nc 10.0.0.1 2000 < /bin/sh` sends a file. `/etc/network` can have two more words: the
gateway, which passes on what goes to other networks, and the name server, as in
`10.0.0.1/24 10.0.0.2 10.0.0.2`. Names are asked for there; only `localhost` is known without.

### Talking to the other side: `ouija` {#ouija}

`ouija` does most other work on the network. It has a command for each kind:

```text
$ ouija call -v 10.0.0.2 2000
$ ouija listen -k 2000
$ ouija knock 10.0.0.2 1-1024
$ ouija relay 8000 10.0.0.2 80
$ ouija serve 80 /home/ann/web
$ ouija trace 10.0.0.2
```

`call` connects to a port and `listen` waits for someone; then each sends its input and writes what comes, as `nc`
does. With `-k`, `listen` takes one client after another, and each gets the whole input if that is a file. `-u` uses
datagrams (UDP): each piece of input is one, `listen` answers whoever spoke first, or last with `-k`, and since
nobody says when it is over, end it with `-w` or Ctrl-C. `-x` shows the bytes that go both ways:

```text
$ echo hello | ouija call -x 10.0.0.2 2000
> 00000000  68 65 6c 6c 6f 0a                                hello.
< 00000000  68 69 20 74 68 65 72 65 0a                       hi there.
```

`knock` tries ports, sixteen at a time, and lists those that are open. *Closed* means that the machine refused, and
*silent* that nothing came back within a second, or as long as `-w` says. Its status is 0 if any is open. Only knock
on machines that are yours, or whose owner agrees.

`relay` passes every connection to its port on to another machine. `serve` shows the files of a directory to web browsers, such as `medium` and
`get`: a directory's `index.html`, or else a list of it. It only reads, and gives nothing above the directory, but
it follows symbolic links, and it can read what its user can. Both take at most 16 clients at once.

`trace` finds the machines that pass packets on to another: it asks with pings that only the first may pass on, then only the
first two, and so on up to 30. Whoever gets one that may go no further usually says so:

```text
$ ouija trace 192.0.2.9
 1  10.0.0.9  412 us
 2  no answer
 3  198.51.100.7  655 us
 4  192.0.2.9  701 us
```

It asks three times at most for each line, and its status is 0 if it gets there. With `make run` it shows only the last
line, for the machine itself, since `passt` sends pings on as its own and leaves out what is said on the way.

Options for all but `serve`, which only has `-v`, and `trace`, which only has `-w`: `-v` says what happens, and `-w SECONDS` gives up when nothing has
happened for so long. `relay` waits 10 seconds for the other machine without it.

**Nothing here is encrypted or asks for a password.** Whoever can reach the port can use it. With `make run` that is only the machine itself,
since nobody can connect to it from outside. Ports below 1024 are for root.

## The programs

| Program | What it does |
| --- | --- |
| `/sbin/init` | The first process: checks the disk and runs `login` |
| `/sbin/setup` | Asks for the first accounts. init runs it on the first boot |
| `seance [calm]` | [The desktop](#desktop) |
| `crypt [DIRECTORY]` | [Files](#files), in a window of the desktop |
| `guise [NAME CHOICE]`, `guise list` | [The settings](#settings), in a window of the desktop; or changing one, or showing them all, without it |
| `murmur TEXT` | Tells the user something, in a corner of the desktop |
| `hour` | A clock, in a window of the desktop |
| `reckon [LINE]` | [A calculator](#desk), in a window; or it works out one line, such as `reckon '2^10 / 3'` |
| `epitaph [FILE]` | [Notes](#desk), or one text file |
| `almanac [list [DAY]]` | [A calendar with alarms](#desk), in a window; or what a day has |
| `ledger [FILE]`, `ledger values FILE` | [A sheet of numbers](#desk), kept as CSV; or what its cells come to |
| `shade [FILE]` | [Draws pictures](#desk) |
| `vision [FILE or DIRECTORY]` | [Shows pictures](#desk) |
| `casket [FILE]`, `casket list FILE`, `casket take FILE DIRECTORY` | [Opens archives](#desk): zip, tar, tar.gz and gz |
| `pulse` | [What the machine does](#desk), and each process |
| `serpent [wait\|HOST]` | [A game](#games): a snake that grows, alone or against another player |
| `crypts [LEVEL]` | [A game](#games): a maze seen from inside |
| `sexton [FILE]` | [Digs levels](#games) for `crypts`, in a window |
| `cairn` | [A game](#games): falling stones that must leave no gaps |
| `omens [1-3]` | [A game](#games): find what is buried in a field |
| `patience` | [A game](#games): the card game for one |
| `regicide [1-3\|wait\|HOST]` | [A game](#games): chess against the machine or another player |
| `hearse [1-3]` | [A game](#games): a race of hearses, in three dimensions; the number is the course |
| `effigy [FILE.obj]` | Shows a [model](#models) in space, which can be turned |
| `dirge [FILE or DIRECTORY]...` | [Plays songs and WAV files](#music), or a song from its input |
| `elegy [FILE or DIRECTORY]...` | [The music player](#player), in a window of the desktop |
| `requiem [FILE]` | [Writes songs](#music) |
| `ivory [FILE]` | [A piano](#music), which records into a song |
| `dirge -o NEW.wav FILE` | Makes a WAV file of a song or another WAV file |
| `medium [ADDRESS or /PATH/FILE]` | [The browser](#browser), in a window of the desktop |
| `tidings` | [News](#news) from the web, RSS and Atom, in a window of the desktop |
| `raven` | [Mail](#mail): reads the letters on a server, in a window of the desktop. It can't send any |
| `raven show FILE`, `raven forget` | A letter that was saved as a file, as text; asks for the server and the name again |
| `coven [ADDRESS [NICK]]` | [A chat](#chat) with others (IRC), in a window of the desktop |
| `tidings add ADDRESS`, `tidings drop ADDRESS`, `tidings gather`, `tidings list [all]` | The same from a shell: a new feed, one less, fetching all, and what isn't read |
| `/sbin/login` | Asks for a name and a password, and runs that user's shell |
| `/sbin/adduser NAME` | Makes an account, with a group of the same name and a home directory |
| `/sbin/adduser NAME GROUP` | Puts an account in a group, and makes the group if needed |
| `/sbin/module` | Lists the loaded kernel modules and the bytes each takes |
| `/sbin/module load FILE...`, `/sbin/module unload NAME...` | Loads and unloads modules. A FILE without a `/` is looked for in `/lib/modules`. `module boot`, which init runs, loads `card` if there is a network card, and what `/etc/modules` names |
| `/sbin/mknod PATH NUMBER` | Makes a device node for the driver with that number |
| `/sbin/net` | Shows the network card, address, gateway and name server |
| `/sbin/net ADDRESS/BITS [GATEWAY [NAMES]]` | Sets them, until the machine stops. Only for root |
| `/sbin/ward` | [The firewall](#ward): is it on, its rules, and how often each was used |
| `/sbin/ward on`, `off`, `allow RULE`, `deny RULE`, `drop NUMBER` | Changes it. Only for root. `ward boot`, which init runs, reads `/etc/ward` |
| `/sbin/net auto` | Asks the network for them. Only for root. `net boot`, which init runs, takes them from `/etc/network` if it exists, and otherwise does this |
| `relic`, `relic add NAME...`, `relic renew`, `relic drop NAME...` | [More programs](#relics) than come with InvisOS |
| `/sbin/rebirth`, `rebirth gather`, `rebirth begin`, `rebirth undo` | [A new InvisOS](#rebirth), and the old one back. `rebirth boot`, which init runs on a machine with a boot disk, says that the new one works |
| `/sbin/curfew [HOST]` | [How wrong the clock is](#curfew), by time servers on the network or by one of your own |
| `/sbin/curfew set [HOST]` | Sets the clock by them. Only for root. `curfew keep`, which init starts, does it again and again |
| `/sbin/halt [-r]` | Stops the machine, or with `-r` restarts it |
| `possess [NAME...]` | [Runs other systems as guests](#guests). Only for root |
| `/sbin/mkfs DEVICE` | Makes an empty file system. **Erases the disk** |
| `/sbin/fsck [-r] DEVICE` | Checks a file system, and with `-r` repairs it. Status 0: no errors; 1: repaired; 4: errors left; 8: can't check it |
| `/sbin/enlarge DEVICE` | Makes a file system as large as its disk, which must not be mounted. Every file stays: [A larger disk](#larger) |
| `/sbin/install` | Puts InvisOS on disk 0. Only for `scripts/install.sh`, which boots it as init |
| `/bin/sh` | The shell |
| `su [-c COMMAND] [NAME]` | A shell as another user, root if NAME is left out, or only a command. Asks for that user's password, except from root |
| `passwd [NAME]` | Changes your password; root can change anyone's |
| `id [NAME]` | Shows your user and groups, or those of an account |
| `chmod MODE FILE...` | Sets permissions, as an octal number such as 644 |
| `chown USER[:GROUP] FILE...` | Gives files to a user and a group. Only for root |
| `echo [WORD...]` | Writes its words and a newline |
| `cat [FILE...]` | Writes the files, or its input if none is named |
| `ls [-l] [PATH...]` | Lists directories. `-l` adds type and permissions, links, owner, group, and size or device number |
| `cp OLD NEW`, `cp OLD... DIRECTORY` | Copies files |
| `mv OLD NEW`, `mv OLD... DIRECTORY` | Renames or moves files and directories |
| `ln [-s] OLD NEW` | Gives a file another name; with `-s`, makes a symbolic link |
| `rm FILE...` | Removes files |
| `mkdir DIRECTORY...`, `rmdir DIRECTORY...` | Makes directories; removes empty ones |
| `pwd` | Writes the working directory |
| `mount DEVICE DIRECTORY`, `umount DIRECTORY...` | Attaches and detaches the file system of a disk |
| `cmp FILE1 FILE2` | Says where two files start to differ. Status 0: they are the same |
| `manifest PROGRAM.veil -o PROGRAM.iasm` | The compiler for [Veil](#veil) |
| `conjure FILE` | An editor for Veil: shows a hidden file in readable form and saves it hidden. Other text, such as `.iasm`, it only shows |
| `unveil FILE...` | Writes hidden files in readable form |
| `veil FILE [NEW]` | Hides a readable file, in its place or in NEW |
| `asm PROGRAM.iasm -o PROGRAM.i` | The assembler |
| `ld [--base ADDRESS] MODULE.i... [--library MODULE.i...] -o IMAGE.i` | The linker |
| `rebuild [-r ROOT] [NAME...]` | Makes programs again from `/src` |
| `wc` | Counts lines, words and bytes |
| `head [-n N]` | Copies the first N lines, 10 if N is left out |
| `tail [-n N] [-c N] [FILE...]` | The last N lines, 10 if N is left out, or the last N bytes |
| `less [FILE...]` | [Shows text](#searching) a screenful at a time |
| `grep [-cilnqrv] PATTERN [FILE...]` | [The lines that fit a pattern](#searching) |
| `find [PATH...] [WHAT...]` | [The files](#searching) below a directory that fit what is asked for; can remove them |
| `sort [-nru] [FILE...]` | Puts lines in order; `-n` by number, `-r` backwards, `-u` each only once |
| `uniq [-cdu] [FILE]` | Leaves out a line that is the same as the one before it; `-c` counts them |
| `diff [-iq] OLD NEW` | Which lines differ between two files. Status 0: none |
| `tar -c\|-t\|-x [-f FILE] [-v] [PATH...]` | [Keeps many files in one](#packing), lists them, or takes them out |
| `gzip [-cdf] [FILE...]` | [Packs files smaller](#packing); `-d` unpacks them |
| `man [NAME]`, `man -k WORD` | [The manual](#searching): a program's page or a chapter; pages about a word |
| `date [+FORMAT]`, `date -s MOMENT` | The day and time, in the zone that [the settings](#settings) say, or else in UTC; root can set them |
| `ps [-l]` | The processes, and with `-l` more about each |
| `top` | The processes, how busy each is and how much memory it has, afresh every second. `q` leaves |
| `df [PATH...]` | How much of a file system is used, in blocks of 1024 bytes |
| `du [-as] [PATH...]` | How much each directory takes, in the same blocks |
| `yes [WORD]` | Writes WORD, or `y`, until something stops it |
| `true`, `false` | End with status 0 and 1 |
| `sleep SECONDS` | Waits that long |
| `kill [-SIGNAL] PID...` | Sends a signal, by number; `SIGTERM` if left out |
| `nice [-n N] [COMMAND...]` | Runs a command with its nice value N higher, 10 if left out, so that others go first. Only root can give a negative N. Without a command, shows the nice value |
| `time COMMAND...` | Runs a command, then says how long it took and how much of that it ran |
| `ping [-n N] HOST` | Asks a machine to answer, N times, 4 if left out. Status 0: it did |
| `lookup NAME` | Asks the name server for the addresses of both kinds |
| `nc HOST PORT`, `nc -l PORT` | Connects to a port, or waits for one connection; sends its input and writes what comes |
| `ouija call [-uvx] [-w SECONDS] HOST PORT` | [Connects to a port](#ouija), over TCP, or UDP with `-u`; sends its input and writes what comes |
| `ouija listen [-kuvx] [-w SECONDS] PORT` | The same, with who connects; with `-k` one after another |
| `ouija knock [-v] [-w SECONDS] HOST PORTS` | Says which ports are open. PORTS is such as `22,80-99` |
| `ouija relay [-v] [-w SECONDS] PORT HOST PORT` | Passes connections on to another machine |
| `ouija serve [-v] PORT DIRECTORY` | Shows files to web browsers |
| `ouija trace [-w SECONDS] HOST` | Says which machines pass packets on to another |
| `get [http[s]://]HOST[:PORT][/PATH] [FILE]` | Downloads from a web server, to FILE or its output. Goes where the server sends it, up to five times, but never from `https` to `http`. Status 0: it has the whole page |
| `uname` | Names the kernel |

### Looking and searching {#searching}

`man` has a page for each program, and all the chapters of this manual: `man grep`, `man shell`, or `man` alone for a list. A program's
page is the comment at the top of its source, so the two can't disagree. The pages are files in `/lib/man`.

`less` shows them, and any other text. Space and `b` go a screen forward and back, Enter and `k` a line, `g` and `G` to the start and the
end, `/TEXT` looks for a text and `n` for the same again; `q` leaves. A line too wide for the terminal goes on below.

```text
$ grep -r -n 'gho?st' /src/include
$ find /home -name '*.txt' -size +10
$ sort names | uniq -c | sort -n -r | head -n 5
$ ps | grep sleep
```

A pattern of `grep` knows `.`, `*`, `+`, `?`, `[a-z]`, `[^a-z]`, `^`, `$` and `\`. There are no brackets for groups and no `|`. The patterns of
`find` are those of the shell; put them in quotes, or the shell expands them first. None of these programs follows a symbolic link
on its way down, so a ring of them does no harm.

### Packing files {#packing}

`tar` and `gzip` use the usual forms, so archives can go to other systems and come from them:

```text
$ tar -c letters | gzip > letters.tar.gz
$ gzip -d < letters.tar.gz | tar -t
$ gzip -d < letters.tar.gz | tar -x
```

An archive has files, directories and symbolic links, with their permissions. What is taken out always lands below the working directory: a `/` at the start
of a name is left out, and a name with `..` in it is refused. A file for `gzip` must be smaller than 4 MiB, and may have 8 MiB once it is unpacked.

## The desktop {#desktop}

`seance` is the desktop, written in Veil. On a machine with a screen, as in VirtualBox, init starts it, and it asks for a name and a
password. When the machine has just started and has a sound card, a few bells sound then. F1 there, or *text login*, gives the login of the console instead. With a screen, `seance` also starts from a shell.

Windows are apparitions in drifting fog. The one in use is nearly solid, with a green outline. The others fade until only an outline and a
title are left, and come back when the pointer nears them. Drag a window by its title, and close it with the `x`.

The strip at the bottom starts a `shell`, `files` or the `web`, opens [the settings](#settings) with `setup`, has [a menu](#menu) of everything else under `more`, switches to calm, leaves, and shows the time. A click on the time opens a clock. If there is a sound card, it also
starts [the music player](#player) with `music`, and shows how loud all sound is: turn the wheel over it, or click on it for silence. The keys for that which some keyboards have work too.

| Key | What it does |
| --- | --- |
| F1 | Hides every window, or brings them back |
| F2 | Opens a shell |
| F3, Alt-Tab | Goes to the window farthest back |
| F4, Alt-Q | Closes the window in use |
| Alt-Space | Opens the menu |
| Alt and an arrow | Puts the window on the left or right half, on the whole screen (up), or back as it was (down) |
| Alt-Shift and an arrow | Moves the window |
| Alt-Ctrl and an arrow | Makes it larger or smaller |
| Alt-1 to Alt-4 | Goes to another of the four places. With Shift, the window in use goes there |
| Alt-C, Alt-V | Copies what is chosen; types it into the window in use |
| Alt-L | Locks the desktop |
| Alt-P, Print Screen | Keeps a picture of the screen, as `screen-1.png` and so on in your home directory |

`man seance` shows the same list. Other keys go to the window in use. The wheel scrolls a terminal back, or moves through the file in `conjure`.

Calm mode has no fog, no fading, no tails, no bells at the start, and no sounds when windows come and go. `seance calm` begins with it, and so does every desktop if there is a file `/etc/calm`, or if the settings say so.

### Files {#files}

`files` in the strip, or `crypt`, shows the files. Those that end in `.i` or `.veil` are empty outlines until the pointer reveals their name and what is
in them. The right side shows what is in the one under the pointer: text, a PNG, JPEG or GIF picture of at most a million pixels, or the names in a
directory. A click opens a directory, or a `.veil` file or text that can be seen, such as `.iasm`, in `conjure`; pictures, archives and `.csv` files
open in [their tools](#desk). The wheel moves the list, or, when the pointer is on the right, what is in the file.

The right button marks files. The left one pulls all that are marked, or just the one it is on, and moves them where you let go: a directory in the
list, `up`, `bin`, or another file window. A terminal gets their names instead, ready for a command, and `vision`, `casket` and `ledger` open the first
one. The list follows by itself when something else changes the directory.

| Key in `crypt` | What it does |
| --- | --- |
| Arrows, Enter | Go through the list, and open |
| Backspace, left | The directory above |
| Space, `a` | Marks one, or all |
| `/` | Searches below this directory: names, and what is in files, `.veil` files too |
| Delete, `d` | Throws away, into the bin |
| `b` | Shows the bin. There Enter puts back, `d` deletes for ever and `e` empties it |
| `r`, `n` | Another name; a new directory |
| `c` or `x`, then `v` | Copies or moves to the directory that is shown when you type `v` |
| Escape | Leaves the search or the bin, or takes the marks away |

Keys work on what is marked, or else on the one that is lit; the buttons only on what is marked. If a file takes the place of another, the old one goes
into the bin too, and a copy beside its original is called `NAME-2`.

**The bin only holds what the file window throws away.** `rm` deletes at once. Things stay in it, and use the disk, until you empty it. It is the
directory `.limbo` in your home: each thing has a numbered directory there, with where it was in `whence`. A search reads at most 2 MiB of each file, stops after
2000 finds, and leaves out the bin, `/dev` and `.i` files, of which it only sees the names.

### Windows, places and the menu {#menu}

A double click on a title fills the screen, and another one brings the old size back. A window that is let go at the left or right edge of the screen
fills that half, and at the top all of it. The right and lower edges of terminals can be pulled. Programs decide themselves whether their window can have
other sizes; most have one, and go to the middle of a half instead.

There are four places for windows, of which one is shown. Pull with the pointer over text in a terminal to choose it: that copies it. The middle button or
Alt-V types it into any window, at most 64 KiB. Newlines in it count as Enter, so look at what you paste into a shell.

The menu has the programs and what the desktop itself can do. The arrows or the first letter choose, Enter starts, and Escape closes it.

`murmur TEXT` shows a text in a corner of the screen for six seconds, from a script for example. Alt-L asks for your password before anybody sees the
windows again; the setting `lock` does so by itself after some minutes. Programs go on meanwhile. A root shell without accounts has nothing to lock with.

### Settings {#settings}

`setup` in the strip, or `guise` in a shell, opens them in a window. The up and down arrows choose, left and right change; so do a click on either
side and the wheel. The desktop changes at once.

| Setting | What it is |
| --- | --- |
| `colours` | Of the desktop: `veil`, `ember`, `moss`, `frost`, `rose`, or `contrast`, which is the easiest to read: solid windows on black that don't fade |
| `fog` | None, thin, full or thick |
| `calm`, `fade` | Calm mode, and whether windows fade while they aren't used |
| `size` | Everything on the screen, half as large again or twice as large. `double` is sharp; `larger` is a little rough |
| `pointer` | How far it goes when the mouse moves |
| `volume`, `sounds` | How loud all sound is when the desktop starts, and whether the desktop has sounds of its own |
| `keys` | What is printed on the keyboard: American, British, German, French, Spanish, Dvorak or Colemak. Alt Gr works. Letters with accents do nothing, since InvisOS has only ASCII. The console, without the desktop, stays American |
| `behind` | What is behind the windows: only the night, a moon over water, a graveyard, or your own picture: `.wallpaper` in your home directory, a PNG, JPEG or GIF file of less than 4 MiB |
| `lock` | After how many minutes without a key or the pointer the desktop locks itself |
| `clock`, `zone` | 24 or 12 hours, and the city whose time it is, with summer time. `date`, `top` and `hour` use it too |

Below are a new password, a new account, the network's address, and `everyone`, which makes your settings those of the whole machine: for the login
and for who has none. They ask on a terminal, the last three for root's password.

The settings are in `.guise` in the home directory, a line for each, and in `/etc/guise` for the whole machine. `guise zone Berlin` changes one from a
shell, and `guise list` shows all of them with their choices.

A program makes a window of its own with `apparition.veil`: `appear` gives it a picture in shared memory to draw on, `changed` has it shown, and
`happening` waits for a key, the pointer or the end. A program that sets `least_size` before `appear` hears `RESIZED`, and answers with `resize_picture`; `copy_text` and
`tell_user` are for copying and for the corner. `carry_files` lets the user pull files out of the window, and a program where they are let go hears
`DROPPED` and gets their paths with `dropped_files`. Both sides talk through their mailboxes, as `messages.veil` says. `hour.veil` is a short example. When its window is
closed it is told so, and has a second to end what it has started; after that `seance` ends it.

## Tools of the desktop {#desk}

Eight programs share the same manners: buttons at the top, questions in the line at the bottom, where Enter agrees and Escape doesn't, and everything
can be done from the keyboard. All but the calculator and the calendar can change size. They are in the menu, and `man` has the keys of each. `files` opens
pictures in `vision`, archives in `casket` and `.csv` files in `ledger`.

`reckon` works out a whole line while you type it. It knows `+ - * / ^ ( ) % !`, `pi`, `e`, comparisons, `if(a > b, x, y)`, and functions such as
`sqrt`, `round`, `ln`, `log`, `sin` and `rad`: `sin(rad(30))` is 0.5. Angles are in radians. `ans` is the last answer. Answers have 12 digits, and `Alt-C` copies one.

`epitaph` keeps notes as plain texts in `notes` in your home directory, a second after you stop typing. Ctrl-Z undoes the last change only, and a removed note is gone.

`almanac` shows a month. Enter writes something on the chosen day: `14:30 dentist`, or a text without a time for the whole day. `b` sets a bell, at that
time or up to a day before, and `r` has it come again every day, week, month or year. The desktop rings the bells, so they need you to be logged in; an alarm that
was missed isn't rung later. All of it is in `.almanac`, a line for each.

`ledger` has 26 columns and 500 rows. A cell that begins with `=` is a formula with everything that `reckon` has, and with cells: `=B2*C2`, or
`=sum(D2:D9)`. Ctrl-D copies the cell above and Ctrl-R the one to the left, and the cells in a formula move along, except those written `$A$1`. A cell without a
value shows `?`, and the bottom line says why. With many cells chosen it shows their sum and average. The CSV file has the formulas; `ledger values FILE`
writes the numbers, for other programs. The widths of columns aren't kept.

`shade` draws with a pen, lines, boxes, circles and a rubber, and fills areas, on pictures of up to 1024 × 768 pixels. It keeps them as PNG. With the arrows
and the space bar it can be used without a pointer.

`vision` shows PNG, JPEG and GIF pictures of up to two million pixels, turns them, makes them larger, and goes through a directory with the arrows. `w` puts one behind the windows.

`casket` shows what is in an archive, and takes out all of it or one file. Nothing can land outside the directory you name: a name with `..` in it is refused,
a `/` in front is left out, and links aren't made. It checks the sums in zip and gz files. It can't open archives with a password, and an archive may have 16 MiB, or 32 MiB
unpacked. To make one, use [`tar` and `gzip`](#packing).

`pulse` shows how busy the machine is, the memory of programs and the disk, second by second, and the processes. `e` asks the chosen one to end and `k` ends it at once, after
a question.

## Games {#games}

Games run in windows of the desktop, so start them from a shell there. They have sound if the machine has a sound card.

`serpent` is steered with the arrows. It ends at the walls and at the snake itself; Enter begins again.

In `cairn` stones fall, and a full row crumbles. Left and right push a stone, up turns it and Z turns it the other way, down hurries it, and Space drops
it. P waits. The more rows are gone, the faster they fall.

`omens` hides things under a field of 9 × 9, 16 × 16 or 30 × 16 places; the number says which. The left button opens a place, and a number there says how many
of the eight around it hold something. The right button marks a place. Once a number has as many marks around it, the left button on it opens the rest. The
keys do the same: arrows, Space and M. Nothing is ever under the first place.

`patience` is Klondike, one card at a time. Drag cards, or click on one and it goes where it can. A click on the pile at the upper left turns the next card,
U takes a move back, as often as you like up to 256 moves, and N deals again.

`regicide` knows all rules of chess, with castling, taking in passing, and the draws by repetition and by too few pieces, but not the one after fifty moves. Click on a
piece, then on one of the places that light up. The machine thinks further ahead the higher the number is. S changes sides, U takes back your last move, and N begins again.

`serpent` and `regicide` can be played by two, on two machines that reach each other over the network. One player types `serpent wait`, the other
`serpent HOST` with the name or address of the first machine; the same goes for `regicide`. In `serpent` whoever hits a wall or a snake has lost, and the next round begins
once both have pressed Enter. In `regicide` who waited has white, there is no undo, and when the game is over N begins another one with the sides changed,
once both want it. The games use UDP port 2666. Nothing they send is encrypted.

`crypts` is a maze seen from inside. Light every candle, then find the gate, which leads to the next of three levels. Ghosts come through walls and
take your light. Some walls can't be seen, only felt.

| Key in `crypts` | What it does |
| --- | --- |
| W, S, up, down | Walk; with Shift, run |
| A, D | Step aside |
| Left, right | Turn |
| E | Opens a door |
| Space | The lantern: drives off ghosts in front of you |
| Q, held | Lifts the veil: shows the walls that can't be seen |
| Tab, held | A map of what you have seen |

`hearse` is a race over three laps through a graveyard at night, against three others. Up and down or W and S drive and brake, left and right or A and D steer.
On the grass a hearse is slow and slides. P waits, and Enter begins again when the race is over. The best time of each course is kept.

`crypts LEVEL` plays a level of your own, and `sexton LEVEL` is where you dig it. Choose a tool on the right, or type its sign, and draw with the left button; the right one fills
the ground in again. The arrows and Space do the same. It says whether every candle and the gate can be reached. S saves, P saves and plays, and U takes back. Without a
name the file is `crypt` in your home directory.

A level is a text with up to 32 lines of 32 characters: `#`, `%` and `=` are walls, `+` a door, `i` a wall that can't be seen, `x` the
gate, `k` a candle, `g` a ghost, `@` the start, and anything else floor.

A game of your own begins with `revel.veil`, which has the frames, keys, pictures, chance and best scores; `serpent.veil` is a short example. `chant.veil` makes sounds,
`tide.veil` has sines and roots, `crown.veil` the rules of chess and the search for a good move, and `tether.veil` ties two
programs together over the network: every number that one says, the other hears once and in order, even if packets get lost.

A game in space summons `aether.veil`: a *body* of corners and faces, with or without a texture, is shown where a *turn* says, as an eye sees it, with light and fog. The
display draws the triangles. `carcass.veil` makes bodies from boxes and wheels, and `effigy.veil` is a short example.

## Models {#models}

`effigy statue.obj` shows a model from a file of the usual format `.obj`, which most programs for models can write. Drag it with the left button or use the arrows; W and S come nearer and
go away, Space stops it and lets it turn, and L moves the light. It takes corners, faces and, from the file that `mtllib` names, plain colours; textures and
smooth shading are left out. A model may have 8192 corners and 12,000 triangles. Without a file it shows the hearse of the game.

## The music player {#player}

*music* in the strip starts `elegy`, or `elegy FILE` or `elegy DIRECTORY` in a shell, which plays that at once. Without one it lists the songs in `/lib/songs` and
what is in the directory `music` in your home, if there is one: songs and WAV files. Files that are neither don't show. Click on a title to hear it. The picture beside it is a different one for each
title, and the ghost in it sings as loud as the music is. Below are the tones that are heard now, from low to high.

Click on the line at the bottom, or drag its mark, to go to another place in the song. *shuffle* mixes the list, and *repeat* plays all of it again and again, or with another click only this song. The line on the right is the
volume of this program alone; the wheel changes it too, when the pointer is in the lower part. A click on the heart before a title says that you love it, and *loved* shows only those. The hearts, the volume, *shuffle* and *repeat* are kept
in the file `.elegy` in your home.

| Key in `elegy` | What it does |
| --- | --- |
| Space | Waits, or goes on |
| Up, down, Enter | Chooses a title in the list, and plays it |
| Left, right | Five seconds back, or on |
| `n`, `p` | The next one, the one before |
| `f`, `l` | Loves the chosen title, or no longer; shows the loved ones, or all |
| `s`, `r` | Shuffle; repeat |
| `+`, `-` | Louder, softer |
| `q` | Ends it |

Fifteen songs come with InvisOS. *Overpass*, *Cellar*, *Fog*, *Catacombs*, *Waltz of the Uninvited*, *Lullaby for a Small Ghost* and *Vigil* are its own. The others are arrangements of old music:
*For Elise* and *Moonlight* after Beethoven, *The Mountain King* after Grieg, *Funeral March* after Chopin, *Gymnopedie* after Satie, and *Greensleeves*, *The Pedlar* and *Day of Wrath*, whose authors nobody knows.

## Music {#music}

`dirge /lib/songs/vigil` plays a song without the mouse, and without the desktop too. It takes any number of songs, WAV files and directories with them, and plays one after another. From a shell in the
desktop it has a window with the list and a picture of the sound. Space makes it wait, `n` and `p` go to the next one and the one before, and `q` ends it. Click on a name to hear it, or
on the line to go there. WAV files may have 8 to 32 bits, whole numbers, any rate and up to eight ears, of which two are heard.

A song is a text:

```text
tempo 100                       # beats in a minute, each of four steps
echo 300 90                     # milliseconds late, up to 680, and how loud, 0 to 200
voice lead square 90 10 60      # name, wave, loudness 0 to 256, milliseconds to rise and to fade
lead c4 - e4 . | g#4 - - .      # a word for each step
```

A note has its octave behind it; `a4` is 440 Hz. `-` holds the note before, `.` is silence, and `|` is only for the eye. A voice that has several lines goes
on where the one before ended. There are up to eight voices of 2048 steps, and the waves are `square`, `saw`, `triangle`, `noise` and `smooth`. If a line isn't right, `dirge` says
which. `requiem FILE` writes such songs on the desktop, without the text; without a name the file is `song` in your home directory. Each voice has a column, with its name and its sound at the top and
a line for each step below. The arrows go anywhere, and on the lines at the top `+` and `-`, or the wheel, change the sound. Type on the first line to rename the voice. What
remarks a file had is lost when it is written.

| Key in `requiem` | What it does |
| --- | --- |
| `zsxdcvgbhnjm`, `q2w3er5t6y7ui` | Notes, on two rows that are laid out like a piano's keys; `[` and `]` change the octave |
| `-`, `.`, Backspace | Holds the note before; silence; clears the step before |
| Space | Plays from here, or stops |
| `I`, `D` | Puts a step in here, or takes it out, in this voice |
| `C`, `V` | Copies 16 steps, and puts them here |
| `N`, `X` | A new voice; removes this one |
| `<` `>`, `(` `)`, `{` `}` | Tempo; how late the echo is, and how loud |
| `W`, `E`, `Q` | Writes the song; makes a WAV file beside it; ends |

`ivory FILE` is a piano. The same two rows of keys play it, by where they are on the keyboard, or click on it. Up and down change the octave, left and right the sound, and Enter plays the song. Space
records: after four beats the song plays, and you play with it until the next Space. Enter then puts it into the song as new voices, each note at the nearest step, and Backspace throws it away.

If the first line of a song is a remark such as `# Vigil: a slow round for an empty house`, `elegy` shows it as the title and what is said about it.

Programs read and play songs with `hymn.veil`, and WAV files with `knell.veil`. `choir.veil` plays a song while the program does other things, and `procession.veil`
is the list and the player that `dirge` and `elegy` share.

## The browser {#browser}

`medium` shows pages of the web. *web* in the strip starts it, or `medium ADDRESS` in a shell; `medium /PATH/FILE` shows a file. Click on the
address, type another one and press Enter. Without `http://` in front it is an `https` address.

| Key | What it does |
| --- | --- |
| Arrows, PageUp, PageDown, Space, Home, End, the wheel | Move the page |
| Backspace, or `<` | Goes back |
| Ctrl-R, or *again* | Loads the page again |
| Ctrl-L | Goes to the address |
| Tab | Goes to the next field of a form; Enter there sends it |
| Escape, or *stop* | Leaves the field, or stops loading |
| Ctrl-T, or `+` | Opens a tab |
| The right button on a link | Opens it in a tab that loads while you read on |
| Ctrl-N, Ctrl-P, or a click on the tab | Shows the next tab, the one before, or that one |
| Ctrl-W, the `x` of a tab, or the right button on it | Closes the tab |
| Ctrl-D, or `*` | Marks the page, or takes the mark away; the star is bright on a marked page |
| Ctrl-B, Ctrl-Y | Shows the bookmarks, or the history |
| Ctrl-S | Saves the page |

The line at the bottom says where the link under the pointer leads, what is happening, or what the page is called. Text shows while the rest of the
page is still coming.

There can be eight tabs, and they are shown below the address when there are at least two. Each has its own way back. Pages load in all of them at the same
time, but pictures and style sheets only in the one that is shown, so they come again when you return to a tab. What you typed into a form is still
there then, with the cursor; passwords too, which are only kept in memory until you leave the page or close the tab. *again* empties the form. A page of more than 1 MiB is fetched again when
its tab is shown, since that much isn't kept. The middle button pastes, as everywhere on the desktop.

`about:history` shows the last 500 pages you have been to, by day, and *Forget it all* there empties it. It stays when the window closes, unlike cookies. It is in `.haunts` in your
home, and the bookmarks are in `.marks`; only you can read them. When `.haunts` has 192 KiB, the older half goes. If a form puts a password into an address, the part after the `?` is not written to either file.
Downloads aren't in the history.

What `medium` can't show, such as an archive or a program, is saved in `downloads` in your home. The page that you were reading stays, and the lower right corner says how much has come. `about:downloads` lists those
of this window, and can stop them. A file that is there already is never replaced: the new one becomes `NAME-2`. Signs in a name other than letters, digits, `-`, `+` and dots become `_`, and
no name begins with a dot. Eight can come at the same time. What breaks off or is stopped is removed, also when the window closes.

It is a browser for reading. It has no JavaScript, so most sites where one logs in don't work. It reads style sheets for colours, bold and
leaning letters, sizes, centring, what is hidden, and where things go: margins, widths, columns, and boxes with text beside them. Newer ways of
placing things (`position`, `flex` and `grid`) aren't there, so on some pages what should stand side by side comes one below the other. The window is dark, so the colours of a page made for white paper are turned round, light for dark, with the same
hues; a page that is dark itself keeps them. Letters outside ASCII become similar ones, or a hollow box.

Pictures come after the text, PNG, JPEG and GIF; the line at the bottom counts them. A GIF that moves shows its first picture. Others, such as SVG and WebP, show what they would show, in words.

Its first page can search Wikipedia. Sites may leave cookies, but only until the window closes, and each site gets only its own. A form on an `https`
page is never sent without encryption.

> Our encryption was made for InvisOS and nobody else has examined it. Don't give `medium` secrets that matter.

## News {#news}

`tidings` gathers news from the web: many sites have a feed, a file with their newest articles, made for programs like this one. It is in the menu
of the desktop. `a` adds a feed by the address of a page, such as `lwn.net`, if that page says where its feed is, or by the address of the feed itself. RSS and Atom work, up to
40 feeds. The feeds are on the left, with how many of their news you haven't read, the news on the right, and below them the text of the
chosen one. Many feeds only have its beginning; Enter opens the whole article in `medium`.

| Key | What it does |
| --- | --- |
| Up, Down, or the pointer | Chooses one of the news, which is read then |
| Left, Right | Goes to another feed; the first one is all of them together |
| Enter, or a second click | Opens the article in `medium` |
| Space | The next one that isn't read |
| `m`, `A` | Says that the chosen one is read or isn't; that all in the list are |
| `u` | Hides what is read, or shows it again |
| `r` | Fetches now |
| `a`, Delete | Adds a feed; drops the chosen one |
| Page Up, Page Down | Moves the text below |
| Alt-C | Copies the address of the article |

While its window is there it fetches the feeds every half hour, four at the same time, and says in the corner how many news came. A feed that can't be fetched is red, and keeps
what it had. The newest 60 of each stay, in the directory `.tidings` in your home, so they can be read without a network. It shows no pictures, letters outside ASCII become
similar ones, and of a feed only the first 2 MiB count.

From a shell, `tidings add`, `drop`, `gather` and `list` do the same without a window.

## Mail {#mail}

`raven` reads the mail that is on a server (IMAP). It can't write or send any. The first time it asks for the server, such as `imap.example.org`, and for your name there, which
it keeps in `.raven` in your home. It asks for the password every time, and keeps it in memory only. Many servers, Google's among them, don't take your usual password
from a program, but give you one that is made for it, in the settings of your account. Some, such as Microsoft's, take none at all, and `raven` can't be used with those.

The folders are on the left, the newest 200 letters of the chosen one on the right, with a dot before those that you haven't read.

| Key | In the list | In a letter |
| --- | --- | --- |
| Up, Down, Page Up, Page Down | Chooses a letter | Moves the text |
| Enter, or a second click | Opens the letter | |
| Left, Right | Goes to another folder | Goes back; opens the next one |
| `n`, `p` | | Opens the next one, or the one before |
| `m` | Read, or not | Not read, or read |
| Delete | Into the bin of the server | The same |
| `s` | | Saves what is attached in `downloads` |
| `r` | Looks for new letters | |
| Escape | | Goes back to the list |

Every five minutes it looks for new letters, and says in the corner how many came. A letter in HTML is shown as text, with the addresses of its links in a list below;
a click on one opens it in `medium`. **Nothing that a letter names is fetched by itself**, so nobody learns from a picture in it that you have read it. What is attached never replaces a file
that is there already: the new one gets a number. Look twice at what strangers attach.

A password is only sent with encryption (TLS 1.3 and X25519, as for [`get`](#networking)). Without it, `raven` only talks to the machine itself, `imap://127.0.0.1`. Delete needs a server that
has a bin and can move letters; `raven` never deletes one for good. Of a letter only the first 1792 KiB come, and what is attached can only be saved if all of it fits. Letters outside ASCII become similar ones; those of
scripts for which there is nothing similar, and of character sets other than UTF-8, Latin-1 and Windows-1252, become `?`.

## A chat {#chat}

`coven` is for talking with others in rooms (IRC). It asks for a server, `irc.libera.chat` if you just press Enter, and for a name to use there; it never takes that of your account.
**Everybody in a room, and the server, see that name, what you say, and usually the network address that you come from.** What you type goes to the room that is shown. Lines that begin with `/` are commands:

| Command | What it does |
| --- | --- |
| `/join #ROOM`, `/part` | Goes into a room; leaves the one that is shown |
| `/msg NICK TEXT` | Says something to one person only |
| `/me TEXT` | Says what you do |
| `/nick NAME`, `/whois NICK` | Another name for yourself; who somebody is |
| `/topic TEXT` | What the room is about |
| `/server ADDRESS`, `/quote LINE`, `/quit` | Goes to another server; sends a line as it is; ends |

Ctrl-N and Ctrl-P, or a click, go to another room. Up and Down bring back what you typed, Page Up and Page Down show what was said before, Tab finishes a name, and a click on
an address opens it in `medium`. A room in which something was said has a number, and a red one if it was said to you; then a corner of the screen shows it too.

The server, the name and the rooms are in `.coven` in your home, and the next time `coven` goes there at once. What was said is in memory only. Connections are encrypted (TLS 1.3 and X25519) unless the address
begins with `irc://`. `coven` can't sign in to an account with SASL, which some servers want; where a line to a service does it, `/msg` works, but that line is on the screen.

## Other systems as guests {#guests}

InvisOS can run other operating systems beside itself, each on a virtual PC of its own: PWNY's PwnSlopSy, CATG64, or another InvisOS. That needs
a PC with an AMD processor, and InvisOS on it without Linux below. On Linux, QEMU with KVM gives such a PC. `scripts/qemu.sh` boots the
same disk as `make run` in it, with a second disk that has the guests:

```sh
python3 os/pack.py guests.img catg64:512=os.img,apps.img pwnslopsy:128=pwnslopsy.img
scripts/qemu.sh guests.img
```

The first command is from the PWNY project. It packs copies of the systems' disks into one image, with the memory that each gets in MiB. A system boots from
its first disk. In InvisOS, as root:

```text
$ possess catg64
help shows the commands.
possess> show catg64
```

| Command | What it does |
| --- | --- |
| `guests` | Lists them |
| `start NAME` | Turns one on. Two can be on at once |
| `show NAME` | Gives it the screen, the keyboard and the mouse. **Alt+F1 leads back.** From one guest, Alt+F2 and Alt+F3 go to the first and the second; at the prompt they do nothing |
| `end NAME` | Turns it off, as if the power failed |
| `count` | How often a second each was stopped since the last `count`, and why |
| `run COMMAND` | Runs a program of InvisOS and waits for it, while the guests go on: `run ping -n 2 10.0.2.16` |
| `leave` | Ends all of them, and `possess` |

`possess NAME...` starts the named ones at once. What a guest writes to its serial port goes to that of the PC, with its name in front. Its
disk is written for real, on the packed image, so shut a system down before you end it.

**What a guest has.** A processor in 16-bit mode, as a BIOS leaves it; the memory it was packed with; up to four IDE disks; a PS/2 keyboard and
mouse with a wheel; a timer, two interrupt controllers, a clock and a serial port that nobody can type at; and a graphics card like VirtualBox's, which offers pictures
up to the size of your screen. A smaller one is in the middle, and of a larger one, which InvisOS as a guest may make, only the middle shows. Its network card is
described below. It has no sound, one processor, and no virtual machines of its own. On a
screen with text, signs that aren't ASCII are replaced by what looks most like them.

**Network.** Each guest has an Intel 82540EM card with an address of its own, made from that of the PC's card. The guests, InvisOS and
whatever the PC's cable leads to are one network. So each guest gets its own IP address by DHCP, and all of them reach each other and the
outside. If the PC has no card, only the guests reach each other. The card never interrupts, and `possess` looks at its registers a
thousand times a second. That is enough for the drivers of CATG64, PwnSlopSy and InvisOS, but not for Linux's. Up to 127 frames wait for a
guest that is busy; more are lost.

**How it works.** The host, `crates/invis-box`, only runs the guest's processor. Whenever the guest uses a port, calls the BIOS or sleeps,
it stops, and `possess` does what the PC would have done: `organs.veil` is its devices, `rites.veil` its BIOS. Each guest runs for up to 4
milliseconds, then the next one.

**How fast it is.** On a Ryzen 7 3700X, with QEMU between, a stop with the smallest answer takes 7 to 8 microseconds. While it reads its disk,
CATG64 is stopped 50,000 times a second, and shows its prompt 3 seconds after `start`, against 1.9 directly in QEMU. PwnSlopSy needs 0.2 seconds in both. Two
guests that wait, one with 1000 and one with 100 timer interrupts a second, take about an eighth of one of the PC's processors. That is fast enough
to leave even the timer and the interrupt controllers in Veil.

## Writing a program {#writing}

All programs are written in [Veil](#veil), and so is nearly all of their library. `main` gets the argument count, the
arguments and the environment, and what it gives back is the exit status. This is `echo`, in readable form:

```text
{{file:userspace/bin/echo.veil}}
```

In assembly a program is a module that includes `userspace/lib/lib.inc` and has a global `main`, with those three in `r1`, `r2`
and `r3`, and the status in `r0`. The programs of the tests are written like that.

The library, in `userspace/lib/`, follows the kernel's calling convention:

| File | What it has |
| --- | --- |
| `lib.veil` | Summon this: what nearly every program needs, which is `calls`, `string`, `io`, `files`, `command` and `groups` |
| `lib.inc` | The same for assembly: the numbers, and the library's functions as `.extern` |
| `sys.inc` | Only the numbers: calls, errors, signals, flags, descriptors, the file system's layout |
| `calls.iasm`, `calls.veil` | A function for each system call built so far, and the same calls and their numbers for Veil. Generated from `syscalls.yaml` |
| `errors.veil` | `error_text`, the words for each error. Also generated |
| `start.iasm` | `start`, `signal`, which sets a handler, and `decode` (a `.string` into bytes) |
| `string.veil` | `strlen`, `same`, `number_in`, `format_number`, and `append` to build strings |
| `io.veil` | `write_all`, `put_cstr`, `put_string`, `put_char`, `put_number`, `whisper`, `error` |
| `files.veil` | `read_file`, `copy_file`, `join_path`, `base_name`, `is_directory`, `run_program` |
| `arguments.veil` | `each_argument` and `transfer`, the main loops of programs like `rm` and `cp` |
| `command.veil` | `exec_command`, which finds a command in `/bin` or `/sbin` and becomes it |
| `threads.iasm` | `thread_start`, `thread_wait`, `lock_take` and `lock_free`. See below |
| `hosts.veil` | `dial_name` (a stream to a machine by its name, with IPv6 or IPv4), `resolve_all` and `find_abodes` (a name into addresses of both kinds), `read_abode` and `put_abode` (an address as text), and the same for IPv4 alone: `dial`, `resolve`, `find_host`, `read_host`, `put_host` |
| `records.veil` | `record_find` and `record_replace`, for files of lines with colons such as `/etc/passwd` |
| `lines.veil` | `next_line`: a file one line at a time |
| `delve.veil` | `delve`: everything below a directory. It calls the program's `met` for each file |
| `semblance.veil` | `resembles`: whether a name fits a pattern such as `*.txt` |
| `vigil.veil`, `meridian.veil` | The calendar: seconds since 1970 become a date, and back; and the time in the user's zone |
| `parlour.veil`, `reckoning.veil` | Only for `summon`, by the tools of the desktop: buttons, keys, a line to type in and files; and working out a formula |
| `etching.veil`, `panorama.veil` | Only for `summon`, by the desktop: writing PNG files, and what is behind the windows |
| `wont.veil`, `heritage.veil`, `keyboards.veil` | Only for `summon`: reading and writing the settings; a value from the environment; and what the keys of other keyboards mean |
| `gaze.veil`, `quill.veil` | The size of the terminal and its keys, for programs that fill it; and the shell's line editing |
| `accounts.veil` | `account_find`, `account_make`, `start_shell`, and `ask`, which reads a line, hidden if need be |
| `password.veil` | `password_check` and `password_line`: hashing passwords, with `digest` |
| `digest.veil` | `digest_start`, `digest_add` and `digest_end`: SHA-256, SHA-384 and SHA-512. `mac_start` and so on for HMAC, `key_extract` and `key_expand` for HKDF |
| `mist.veil` | `mist_hide` and `mist_lift`: ChaCha20-Poly1305, which hides a text and notices any change to it. |
| `pact.veil` | `pact_offer` and `pact_agree`: X25519, with which two sides agree on a secret |
| `curves.veil`, `seals.veil` | `curve_check`, and `seal_check` and `seal_check_pss`: checking ECDSA and RSA signatures |
| `witness.veil` | `witness_check`: is a server who it says it is? Reads its certificates and follows them up to `/etc/trust`. `witness_reason` says in words why not, and `witness_signed` whether the server signed something |
| `shroud.veil` | `shroud_open`, `shroud_read`, `shroud_write` and `shroud_close`: TLS 1.3 over a stream that `dial` gave. They give a negative number if something is wrong, and `shroud_reason` says what |
| `errand.veil` | `errand_open`, `errand_read` and `errand_close`: pages from web servers, with or without encryption; `errand_send` also sends a form, and `errand_next` asks for another page over the same connection. `address_join` says where a link leads, and `errand_reason` what went wrong |
| `bones.veil` | `bones_begin`, `bones_take` and `bones_end`: the tree of a web page, read piece by piece. `bone`, `bone_text` and `bone_says` look at it. No page is an error |
| `crumbs.veil` | Cookies, for who gives it room for a jar with `crumbs_use`. Several processes can use a jar at the same time; who ends one of them calls `crumbs_hold` before and `crumbs_let` after |
| `haunts.veil` | Only for `summon`: the history and the bookmarks of `medium`: `haunts_note`, `haunts_load`, `haunts_forget`, `is_marked`, `mark_drop` |
| `limbo.veil` | Only for `summon`: the bin of `crypt`, with `limbo_take` and `limbo_give`; and `tree_copy`, `tree_move` and `tree_remove` for whole directories |
| `likeness.veil`, `unfurl.veil` | Only for `summon`: `likeness_read` and `likeness_make` turn PNG, JPEG and GIF into pixels of a size one chooses; `unfurl_all` undoes zlib's packing |
| `bequest.veil` | Only for `summon`: what `relic` and `rebirth` share: the address and the key, the signature of a list, and fetching and checking files |
| `vessels.veil`, `organs.veil`, `rites.veil` | Only for `summon`, by `possess`: the blocks for `/dev/vessel`; the devices of a guest's PC; and its BIOS |
| `limbs.veil`, `visage.veil` | Only for `summon`, by the browser: `limbs_lay` finds a place for every word and box of that tree, and `face_of` and `put_styled` draw letters that are large, bold, leaning and of different widths |
| `pall.veil` | Only for `summon`: `pall_read` reads a style sheet, and `look_of` says how an element of the tree looks: its colours, letters, alignment, margins and width, and whether it is shown |
| `gazette.veil` | Only for `summon`, by `tidings`: `gather_all` has feeds fetched, `feed_read` finds the news in one, and `choose_items` puts all in one order |
| `relics.veil` | Only for `summon`: what news and letters have in common: their dates, HTML's names of signs, and bytes of several character sets |
| `missive.veil` | Only for `summon`, by `raven`: `letter_read` takes a letter apart (MIME), `piece_decode` gives what is attached, and `letter_text` its text |
| `bond.veil` | Only for `summon`, by `coven` and `raven`: a connection by an address, with or without encryption: `bond_address`, `bond_open`, `bond_read`, `bond_write`, `bond_close` |
| `signs.veil` | Signs beyond ASCII: their names in HTML, UTF-8, and `sign_put`, which gives the nearest thing that our letters can write |
| `sums.veil`, `rows.iasm` | Calculating with numbers of up to 4096 bits, modulo another. `rows` has the loops that carry from word to word |
| `groups.veil` | `load_groups`, `save_groups`, `encode_number`, `read_number`, `checksum`: invisible files |
| `opcodes.veil` | The opcode table, for `asm`. Generated from `opcodes.yaml` |
| `numbers.veil` | The numbers of errors, signals, flags and requests, for the kernel and programs. Generated from `syscalls.yaml` |
| `invisfs.veil` | The layout of the disk, for `mkfs` and `fsck`. Generated from `include/invisfs.inc` |
| `veil.iasm` | What every program in Veil needs while it runs, and `parse_number` for assembly |
| `hidden.veil` | `reveal` and `conceal`: reading and writing Veil files |

Those that begin with `grave` are modules of their own, as [the last appendix](#veil) explains; `arguments`, `opcodes`, `invisfs`,
`hidden` and the files for drawing become part of the program that summons them.

Text from `.string`, or `carved "text"`, is stored as groups, two for each byte, so a program turns it into bytes
with `decode` before passing it to the kernel; `put_string` does that itself.

A program starts a thread with `thread_start`: a function in `r1` and its argument in `r2`. It gets
a stack of 256 KiB, and at most 48 can exist at once. Wait for each with
`thread_wait`, which also gives the stack back. A lock is an 8-byte word that starts as 0, and is
aligned: between `lock_take` and `lock_free`, with its address in `r1`, no other thread has it.
Functions that keep data in the library's own memory, such as `stat`'s helpers and
`run_program`, are not for two threads at once. [Threads](#threads) says how the kernel sees them.

To draw, use `glass` from Veil (`userspace/lib/glass.veil`): `glass_open` takes the screen, ghosts such as `fill`, `paste` and `stamp`
collect drawings on it or on a picture in memory, and `glass_flush` has them done. `pointer_next` waits for the mouse.
`tests/screen/draw/` is an example. `terminal_start`, from `terminal.veil`, runs a program on a terminal of its own.

To write a driver, see [Loadable modules](#modules). Put it in `modules/NAME.veil`, and it becomes
`/lib/modules/NAME`; or make one inside InvisOS with
`manifest /src/modules/zero.veil -o /tmp/zero.iasm` and then `asm /tmp/zero.iasm -o /lib/modules/zero`.

To add a program, put `NAME.iasm` or `NAME.veil` in `userspace/bin`, run `make invis`, then `make run`.

## Writing in Veil {#writing-veil}

To learn it step by step there is a course of twelve lessons. It is a [relic](#relics):

```text
$ su -c 'relic add apprentice'
$ apprentice
```

Each lesson explains something, opens a small program in the editor to be changed, compiles it and says whether it does what it should, or what it did
instead. There are hints and answers. `apprentice` goes on where you stopped, `apprentice 5` is the fifth lesson, and the programs stay in `~/apprentice`.
`apprentice make hello.veil` also compiles any other program of your own, and then the three commands below aren't needed: it brings the library along.

Veil is easier than assembly, and its source is invisible. [The last appendix](#veil) has the whole language. Inside InvisOS,
`conjure` edits it:

```text
$ conjure /tmp/hello.veil
```

The arrows, Home, End, Page Up and Page Down move, and Enter keeps the indentation, so type the
four spaces only on the first line of a block. Pasted text stays as it is. The wheel, or Ctrl with
the up or down arrow, moves the view, and the cursor only to keep it on the screen. Ctrl-W writes the file and Ctrl-X leaves. Type this:

```text
summon lib

ghost six n
    > n times 6

ghost main
    whisper six 7
    > 0
```

Then, once root has run `rebuild` so that the library's `.i` files are there:

```text
$ manifest /tmp/hello.veil -o /tmp/hello.iasm
$ asm /tmp/hello.iasm -o /tmp/hello.i
$ cd /src/userspace/lib
$ ld --base 0x1_0000 /tmp/hello.i --library start.i calls.i io.i errors.i string.i veil.i -o /tmp/hello
$ /tmp/hello
42
```

`cat` shows nothing of `/tmp/hello.veil`; `unveil` does. For a program in `/src/userspace/bin`, `rebuild NAME` does all the steps.
On Linux, `scripts/veil.py show` and `hide` take the place of `conjure`, and `make invis` compiles.

## Rebuilding InvisOS {#rebuild}

InvisOS can make its own programs. As root:

```text
$ rebuild
```

This compiles and assembles everything in `/src/userspace`, links the programs, and puts them in
`/bin` and `/sbin`, where they replace the ones in use. `rebuild cat ls` makes only those two, and
`rebuild -r /tmp` puts them in `/tmp/bin` and `/tmp/sbin` instead. Everything together takes about
20 seconds. It stops at the first mistake, and each program is replaced only when its new file is
whole. If a program you need no longer works, `make run` can't tell, because the files on your
Linux system have not changed: delete `images/invisos.img.programs` and the next `make run` installs
them all again.

Every program comes out byte for byte the same as on Linux, and the compiler is one of them. The test
`tests/disk/rebuild/` checks that, and then rebuilds with the rebuilt tools. The kernel is not
rebuilt, as it isn't on the disk: the VM loads it from `build/kernel.i`.

For assembly there is no editor, but `cat > FILE`, ended by Ctrl-D, is enough for a small program:

```text
$ cat > /tmp/hello.iasm
    .include "/src/userspace/lib/lib.inc"
    .global main
main:
    LIT r1, STDOUT
    LEA r2, text
    CALL put_string
    CLEAR r0
    RET
text: .string "Made inside InvisOS\n"
$ asm /tmp/hello.iasm -o /tmp/hello.i
$ cd /src/userspace/lib
$ ld --base 0x1_0000 /tmp/hello.i --library start.i calls.i io.i errors.i string.i -o /tmp/hello
$ /tmp/hello
Made inside InvisOS
```

The library's `.i` files are there once root has run `rebuild`.
