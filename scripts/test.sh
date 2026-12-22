#!/usr/bin/env bash
# Unit tests, golden-file tests, acceptance programs and debugger sessions.
# With --files, only check that the .iasm and .i files are right.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${1-}" = --files ] || cargo test --quiet --workspace --locked --offline
cargo build --quiet --workspace --locked --offline

asm=target/debug/invis-asm
ld=target/debug/invis-ld
vm=target/debug/invis-vm
dbg=target/debug/invis-dbg
# Where the kernel and user programs are linked; kernel/kernel.inc agrees.
kernel_base=0x8000_0000_0000
user_base=0x1_0000
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0
passed=0

ok() { passed=$((passed + 1)); echo "ok: $1"; }
fail() { failed=$((failed + 1)); echo "FAILED: $1" >&2; }

# Every .iasm, and what the compiler makes of every program in Veil, must produce the
# committed .i, and survive disassembly.
if scripts/manifest.py "$tmp/veil"; then
    ok "every program in Veil compiles"
else
    fail "programs in Veil"
fi
while read -r source; do
    invis=${source#"$tmp/veil/"}
    invis=${invis%.iasm}.i
    if "$asm" "$source" -o "$tmp/new.i" && cmp "$tmp/new.i" "$invis"; then
        ok "${source#"$tmp/veil/"} assembles to $invis"
    else
        fail "${source#"$tmp/veil/"} does not match $invis (run make invis if the change is intended)"
        continue
    fi
    if "$asm" -d "$invis" >"$tmp/again.iasm" &&
        "$asm" "$tmp/again.iasm" -o "$tmp/again.i" && cmp "$tmp/again.i" "$invis"; then
        ok "$invis survives disassembly"
    else
        fail "$invis changes when disassembled and reassembled"
    fi
done < <(find kernel drivers modules userspace tests "$tmp/veil" -name '*.iasm' | sort)

if python3 scripts/syscalls.py --check; then
    ok "the files made from syscalls.yaml are current"
else
    fail "syscalls.yaml"
fi

if python3 scripts/check_invisible.py; then
    ok "invisible characters are only in .i and .veil files"
else
    fail "invisible characters"
fi

if python3 scripts/build_manual.py --check; then
    ok "the manual is built from its current sources"
else
    fail "manual"
fi

finish() {
    echo "test: $passed passed, $failed failed"
    [ "$failed" -eq 0 ]
    exit
}
[ "${1-}" != --files ] || finish

# NAME.expected holds the exact output of a program that must exit 0.
# NAME.trap holds the message of a program that must trap (status 70).
# A directory NAME/ holds modules that are linked into one program, with any
# others that its file `link` names, one path per line.
for program in tests/acceptance/*.i tests/acceptance/*/; do
    name=${program%.i}
    name=${name%/}
    if [ -d "$program" ]; then
        extra=()
        [ ! -f "$program/link" ] || mapfile -t extra <"$program/link"
        if ! "$ld" "$program"*.i "${extra[@]}" -o "$tmp/image.i"; then
            fail "$program does not link"
            continue
        fi
        run=$tmp/image.i
    else
        run=$program
    fi
    status=0
    timeout 10 "$vm" "$run" >"$tmp/out" 2>"$tmp/err" </dev/null || status=$?
    if [ -f "$name.expected" ]; then
        if [ "$status" -eq 0 ] && cmp "$tmp/out" "$name.expected"; then
            ok "$program runs"
        else
            fail "$program: status $status $(cat "$tmp/err")"
        fi
    elif [ -f "$name.trap" ]; then
        if [ "$status" -eq 70 ] && [ "$(cat "$tmp/err")" = "invis-vm: $(cat "$name.trap")" ]; then
            ok "$program traps"
        else
            fail "$program: status $status $(cat "$tmp/err")"
        fi
    else
        fail "$program has no .expected or .trap file"
    fi
done

# System tests: the kernel boots with the programs in tests/system/NAME/ as boot
# modules, in name order. NAME.expected holds the exact output, which must end
# with status 0, and two deterministic runs must leave identical traces.
if "$ld" --base "$kernel_base" kernel/*.i drivers/*.i -o "$tmp/kernel.i"; then
    ok "the kernel links"
else
    fail "the kernel does not link"
fi
for dir in tests/system/*/; do
    name=${dir%/}
    programs=()
    for program in "$dir"*.i; do
        image=$tmp/$(basename "$program")
        "$ld" --base "$user_base" "$program" -o "$image" || fail "$program does not link"
        programs+=("$image")
    done
    status=0
    for run in 1 2; do
        timeout 60 "$vm" --deterministic --trace "$tmp/trace$run" "$tmp/kernel.i" "${programs[@]}" \
            >"$tmp/out$run" 2>"$tmp/err" </dev/null || status=$?
    done
    if [ "$status" -ne 0 ] || ! cmp "$tmp/out1" "$name.expected"; then
        fail "$dir: status $status $(cat "$tmp/err")"
    elif ! cmp -s "$tmp/trace1" "$tmp/trace2" || ! cmp -s "$tmp/out1" "$tmp/out2"; then
        fail "$dir: two deterministic runs differ"
    else
        ok "$dir runs, the same way twice"
    fi
done

# Session tests: InvisOS boots with the kernel, the programs in userspace/ under
# their paths, and any programs in tests/session/NAME/ as /test/FILE, linked with
# the library. NAME.input is typed at its console; NAME.expected holds the exact
# output, which must end with status 0. Two deterministic runs must leave
# identical traces.
./scripts/userspace.sh "$tmp/root"
for input in tests/session/*.input; do
    name=${input%.input}
    modules=()
    while read -r image; do
        path=${image#"$tmp/root"}
        modules+=("${path%.i}=$image")
    done < <(find "$tmp/root" -name '*.i' | sort)
    if [ -d "$name" ]; then
        for program in "$name"/*.i; do
            image=$tmp/test-$(basename "$program")
            "$ld" --base "$user_base" "$program" --library userspace/lib/*.i -o "$image" ||
                fail "$program does not link"
            modules+=("/test/$(basename "$program" .i)=$image")
        done
    fi
    status=0
    for run in 1 2; do
        timeout 60 "$vm" --deterministic --trace "$tmp/trace$run" "$tmp/kernel.i" "${modules[@]}" \
            <"$input" >"$tmp/out$run" 2>"$tmp/err" || status=$?
    done
    if [ "$status" -ne 0 ] || ! cmp "$tmp/out1" "$name.expected"; then
        fail "$input: status $status $(cat "$tmp/err")"
    elif ! cmp -s "$tmp/trace1" "$tmp/trace2" || ! cmp -s "$tmp/out1" "$tmp/out2"; then
        fail "$input: two deterministic runs differ"
    else
        ok "$input runs, the same way twice"
    fi
done

# Disk tests: InvisOS is installed on a disk of 8192 blocks, or as many as the file
# NAME/blocks says, with any programs in tests/disk/NAME/ as /test/FILE. It boots from
# that disk once for each NAME/N.input, which is typed at its console, with an empty
# second disk of 256 blocks. NAME.expected holds the output of all the boots. After
# each, check_disk.py must find nothing wrong. Doing it twice must give identical
# disks. There are no accounts, and a boot module named /boot/single makes init start a
# shell at once, unless there is a file NAME/accounts. With a file NAME/everywhere, the
# first session is also stopped after every number of disk writes (see stop_test.py),
# and what the file holds is typed at the next boot; it must lead to "echo alive".
# Kernel modules in NAME/modules/ are on the disk as /test/modules/FILE, and what is in
# NAME/files/ as /test/files/FILE.
# With a file NAME/again InvisOS is installed again before every boot but the first, as an update is.
# With a file NAME/sources the source of the programs is on the disk too, in /src.
disk_session() { # directory, output, image
    rm -f "$3" "$3.second"
    truncate -s "$((blocks * 4096))" "$3"
    truncate -s 1M "$3.second"
    ./scripts/install.sh "$3" "$tmp/kernel.i" "$tmp/root" "${programs[@]}" || return
    cp "$3" "$3.new"
    local input first=1
    single=(/single=/dev/null)
    [ ! -f "$1accounts" ] || single=()
    for input in "$1"*.input; do
        if [ -z "$first" ] && [ -f "$1again" ]; then
            ./scripts/install.sh "$3" "$tmp/kernel.i" "$tmp/root" "${programs[@]}" || return
        fi
        first=
        timeout 300 "$vm" --deterministic --disk "$3" --disk "$3.second" \
            "$tmp/kernel.i" "${single[@]}" <"$input" 2>&1 || return
        python3 scripts/check_disk.py "$3" 2>&1 || return
    done >"$2"
}
for dir in tests/disk/*/; do
    name=${dir%/}
    programs=()
    for program in "$dir"*.i; do
        [ -f "$program" ] || continue
        image=$tmp/disk-$(basename "$program")
        "$ld" --base "$user_base" "$program" --library userspace/lib/*.i -o "$image" ||
            fail "$program does not link"
        programs+=("/test/$(basename "$program" .i)=$image")
    done
    for module in "$dir"modules/*.i; do
        [ ! -f "$module" ] || programs+=("/test/modules/$(basename "$module" .i)=$module")
    done
    for file in "$dir"files/*; do
        [ ! -f "$file" ] || programs+=("/test/files/$(basename "$file")=$file")
    done
    if [ -f "$dir/sources" ]; then
        mapfile -t -O "${#programs[@]}" programs < <(./scripts/sources.sh)
    fi
    blocks=8192
    [ ! -f "$dir/blocks" ] || blocks=$(cat "$dir/blocks")
    if ! disk_session "$dir" "$tmp/out1" "$tmp/disk1" || ! cmp "$tmp/out1" "$name.expected"; then
        fail "$dir: $(tail -n 3 "$tmp/out1")"
    elif ! disk_session "$dir" "$tmp/out2" "$tmp/disk2" || ! cmp -s "$tmp/out1" "$tmp/out2" ||
        ! cmp -s "$tmp/disk1" "$tmp/disk2"; then
        fail "$dir: two deterministic runs differ"
    elif [ -f "$dir/everywhere" ] &&
        ! python3 scripts/stop_test.py "$vm" "$tmp/kernel.i" "$tmp/disk1.new" "${dir}1.input" \
            "${dir}everywhere" "${single[@]}"; then
        fail "$dir: a sudden stop did harm"
    else
        ok "$dir runs, the same way twice"
    fi
done

# Screen tests: booted as a session test, on a machine with a screen. NAME.script says what is
# typed and what the pointer does, and when; NAME.expected is the console's output, and the
# pictures that the script takes must be those in NAME/, pixel for pixel (scripts/picture.py).
# A script can begin with "# screen WIDTHxHEIGHT"; otherwise it has 480 x 270 pixels. With a line
# "# disk" it boots from a disk, to a root shell, or with "# accounts" as well to the login; files in
# NAME/files/ are then /test/files/FILE.
for script in tests/screen/*.script; do
    name=${script%.script}
    modules=()
    while read -r image; do
        path=${image#"$tmp/root"}
        modules+=("${path%.i}=$image")
    done < <(find "$tmp/root" -name '*.i' | sort)
    for program in "$name"/*.i; do
        [ -f "$program" ] || continue
        image=$tmp/screen-$(basename "$program")
        "$ld" --base "$user_base" "$program" --library userspace/lib/*.i -o "$image" ||
            fail "$program does not link"
        modules+=("/test/$(basename "$program" .i)=$image")
    done
    size=$(sed -n '1s/^# screen //p' "$script")
    disk=()
    if grep -q '^# disk$' "$script"; then
        extra=()
        for program in "$name"/*.i; do
            [ -f "$program" ] || continue
            extra+=("/test/$(basename "$program" .i)=$tmp/screen-$(basename "$program")")
        done
        for file in "$name"/files/*; do
            [ -f "$file" ] || continue
            extra+=("/test/files/$(basename "$file")=$file")
        done
        rm -f "$tmp/screen-disk"
        truncate -s 32M "$tmp/screen-disk"
        ./scripts/install.sh "$tmp/screen-disk" "$tmp/kernel.i" "$tmp/root" "${extra[@]}" ||
            fail "$script has no disk"
        disk=(--disk "$tmp/screen-disk")
        modules=(/single=/dev/null)
        if grep -q '^# accounts$' "$script"; then
            modules=()
        fi
    fi
    rm -rf "$tmp/pictures"
    mkdir "$tmp/pictures"
    status=0
    timeout 120 "$vm" --deterministic "${disk[@]}" --screen "${size:-480x270}" --script "$script" \
        --pictures "$tmp/pictures" "$tmp/kernel.i" "${modules[@]}" \
        </dev/null >"$tmp/out1" 2>"$tmp/err" || status=$?
    same=1
    for picture in "$name"/*.png "$tmp/pictures"/*.ppm; do
        picture=$(basename "${picture%.*}")
        python3 scripts/picture.py "$tmp/pictures/$picture.ppm" "$name/$picture.png" || same=0
    done
    if [ "$status" -ne 0 ] || [ "$same" -eq 0 ] || ! cmp "$tmp/out1" "$name.expected"; then
        fail "$script: status $status $(cat "$tmp/err")"
    else
        ok "$script gives the expected pictures"
    fi
done

# The network: two machines joined by a cable that loses and damages frames. This one runs in
# real time, so it isn't the same each time, and only says what went wrong.
truncate -s 32M "$tmp/net-disk"
if ! ./scripts/install.sh "$tmp/net-disk" "$tmp/kernel.i" "$tmp/root"; then
    fail "the network test has no disk"
else
    # At the same time, since they mostly wait
    timeout 600 python3 scripts/ouija_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk" >"$tmp/ouija" 2>&1 &
    ouija=$!
    timeout 200 python3 scripts/guest_test.py >"$tmp/guests" 2>&1 &
    guests=$!
    timeout 300 python3 scripts/systems_test.py >"$tmp/systems" 2>&1 &
    systems=$!
    if timeout 600 python3 scripts/net_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk"; then
        ok "two machines talk over a bad network"
    else
        fail "two machines don't talk over a bad network"
    fi
    if wait "$ouija"; then
        ok "two machines use ouija"
    else
        fail "ouija between two machines: $(cat "$tmp/ouija")"
    fi
    if wait "$guests"; then
        ok "guests: $(tail -n 1 "$tmp/guests")"
    else
        fail "guests: $(cat "$tmp/guests")"
    fi
    if wait "$systems"; then
        ok "real systems as guests: $(tail -n 1 "$tmp/systems")"
    else
        fail "real systems as guests: $(cat "$tmp/systems")"
    fi
fi

# Debugger sessions: NAME.commands is typed while debugging tests/acceptance/NAME.i,
# and NAME.session is the exact result. NAME.reveal is the result of --reveal.
for commands in tests/debugger/*.commands; do
    name=$(basename "$commands" .commands)
    if timeout 10 "$dbg" "tests/acceptance/$name.i" <"$commands" >"$tmp/out" &&
        diff "$tmp/out" "tests/debugger/$name.session"; then
        ok "$commands"
    else
        fail "$commands"
    fi
done
for expected in tests/debugger/*.reveal; do
    name=$(basename "$expected" .reveal)
    if "$dbg" --reveal "tests/acceptance/$name.i" >"$tmp/out" && diff "$tmp/out" "$expected"; then
        ok "$expected"
    else
        fail "$expected"
    fi
done

finish
