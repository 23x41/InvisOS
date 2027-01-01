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

# each FUNCTION ARGUMENT...: calls it once for each argument, a few at the same time, since none of
# them needs another. Each has a directory of its own, $own, and what it says comes in order.
at_once=$(($(nproc) / 3))
[ "$at_once" -ge 1 ] || at_once=1
[ "$at_once" -le 5 ] || at_once=5
each() {
    local work=$1 argument i=0 count
    shift
    for argument in "$@"; do
        while [ "$(jobs -rp | wc -l)" -ge "$at_once" ]; do wait -n || true; done
        mkdir "$tmp/$work-$i"
        (own=$tmp/$work-$i && "$work" "$argument" >"$own/said" 2>&1) &
        i=$((i + 1))
    done
    wait || true
    count=$i
    for ((i = 0; i < count; i++)); do
        cat "$tmp/$work-$i/said"
        passed=$((passed + $(grep -c '^ok: ' "$tmp/$work-$i/said" || true)))
        failed=$((failed + $(grep -c '^FAILED: ' "$tmp/$work-$i/said" || true)))
        grep -q '^ok: \|^FAILED: ' "$tmp/$work-$i/said" || fail "$work $((i + 1)) ended without a result"
        rm -rf "$tmp/$work-$i"
    done
}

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
done < <(find kernel drivers modules userspace packages tests "$tmp/veil" -name '*.iasm' | sort)

if python3 scripts/syscalls.py --check; then
    ok "the files made from syscalls.yaml are current"
else
    fail "syscalls.yaml"
fi

if (cd scripts && python3 manpages.py --check); then
    ok "the pages that man shows are current"
else
    fail "man pages"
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

if [ ! -d rebirth ] || python3 scripts/rebirth.py --check; then
    ok "the last release is whole and signed"
else
    fail "rebirth"
fi
if python3 scripts/reliquary.py --check; then
    ok "the packages are published as they are here"
else
    fail "reliquary"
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
system_test() {
    local dir=$1
    name=${dir%/}
    programs=()
    for program in "$dir"*.i; do
        image=$own/$(basename "$program")
        "$ld" --base "$user_base" "$program" -o "$image" || fail "$program does not link"
        programs+=("$image")
    done
    status=0
    for run in 1 2; do
        timeout 60 "$vm" --deterministic --trace "$own/trace$run" "$tmp/kernel.i" "${programs[@]}" \
            >"$own/out$run" 2>"$own/err" </dev/null || status=$?
    done
    if [ "$status" -ne 0 ] || ! cmp "$own/out1" "$name.expected"; then
        fail "$dir: status $status $(cat "$own/err")"
    elif ! cmp -s "$own/trace1" "$own/trace2" || ! cmp -s "$own/out1" "$own/out2"; then
        fail "$dir: two deterministic runs differ"
    else
        ok "$dir runs, the same way twice"
    fi
}
each system_test tests/system/*/

# Session tests: InvisOS boots with the kernel, the programs in userspace/ under
# their paths, and any programs in tests/session/NAME/ as /test/FILE, linked with
# the library. NAME.input is typed at its console; NAME.expected holds the exact
# output, which must end with status 0. Two deterministic runs must leave
# identical traces. With a file NAME.sound the machine has a sound card, and what it played,
# a WAV file, must have the checksum in it.
./scripts/userspace.sh "$tmp/root"
session_test() {
    local input=$1
    name=${input%.input}
    modules=()
    while read -r image; do
        path=${image#"$tmp/root"}
        modules+=("${path%.i}=$image")
    done < <(find "$tmp/root" -name '*.i' | sort)
    if [ -d "$name" ]; then
        for program in "$name"/*.i; do
            image=$own/test-$(basename "$program")
            "$ld" --base "$user_base" "$program" --library userspace/lib/*.i -o "$image" ||
                fail "$program does not link"
            modules+=("/test/$(basename "$program" .i)=$image")
        done
    fi
    status=0
    for run in 1 2; do
        sound=()
        [ ! -f "$name.sound" ] || sound=(--sound "$own/sound$run")
        timeout 60 "$vm" --deterministic "${sound[@]}" --trace "$own/trace$run" "$tmp/kernel.i" "${modules[@]}" \
            <"$input" >"$own/out$run" 2>"$own/err" || status=$?
    done
    if [ "$status" -ne 0 ] || ! cmp "$own/out1" "$name.expected"; then
        fail "$input: status $status $(cat "$own/err")"
    elif ! cmp -s "$own/trace1" "$own/trace2" || ! cmp -s "$own/out1" "$own/out2"; then
        fail "$input: two deterministic runs differ"
    elif [ -f "$name.sound" ] && ! { sha256sum <"$own/sound1" | cmp - "$name.sound" && cmp "$own/sound1" "$own/sound2"; }; then
        fail "$input: it sounds different"
    else
        ok "$input runs, the same way twice"
    fi
}
each session_test tests/session/*.input

# Disk tests: InvisOS is installed on a disk of 16384 blocks, or as many as the file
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
# With a file NAME/packages the programs of packages/ are on it, with their files.
packages() { # says what install.sh needs for them
    local program folder file module
    for program in packages/*/*.i; do
        folder=$(dirname "$program")
        "$ld" --base "$user_base" "$program" --library userspace/lib/*.i -o "$own/package-$(basename "$program")" ||
            return
        echo "/bin/$(basename "$folder")=$own/package-$(basename "$program")"
        find "$folder" -path '*/root/*' -type f | sort | while read -r file; do echo "${file#"$folder/root"}=$file"; done
        [ ! -f "$folder/library" ] || for module in $(cat "$folder/library"); do
            echo "/lib/$(basename "$folder")/library/$module.i=userspace/lib/$module.i"
        done
    done
}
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
        timeout 900 "$vm" --deterministic --disk "$3" --disk "$3.second" \
            "$tmp/kernel.i" "${single[@]}" <"$input" 2>&1 || return
        python3 scripts/check_disk.py "$3" 2>&1 || return
    done >"$2"
}
disk_test() {
    local dir=$1
    name=${dir%/}
    programs=()
    for program in "$dir"*.i; do
        [ -f "$program" ] || continue
        image=$own/disk-$(basename "$program")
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
    [ ! -f "$dir/packages" ] || mapfile -t -O "${#programs[@]}" programs < <(packages)
    blocks=16384
    [ ! -f "$dir/blocks" ] || blocks=$(cat "$dir/blocks")
    # Both at the same time: neither uses anything of the other.
    disk_session "$dir" "$own/out2" "$own/disk2" 2>"$own/err2" &
    local second=$! first_ended=0 second_ended=0
    disk_session "$dir" "$own/out1" "$own/disk1" || first_ended=1
    wait "$second" || second_ended=1
    if [ "$first_ended" -ne 0 ] || ! cmp "$own/out1" "$name.expected"; then
        fail "$dir: $(tail -n 3 "$own/out1")"
    elif [ "$second_ended" -ne 0 ] || ! cmp -s "$own/out1" "$own/out2" ||
        ! cmp -s "$own/disk1" "$own/disk2"; then
        fail "$dir: two deterministic runs differ"
    elif [ -f "$dir/everywhere" ] &&
        ! python3 scripts/stop_test.py "$vm" "$tmp/kernel.i" "$own/disk1.new" "${dir}1.input" \
            "${dir}everywhere" "${single[@]}"; then
        fail "$dir: a sudden stop did harm"
    else
        ok "$dir runs, the same way twice"
    fi
}
each disk_test tests/disk/*/

# Screen tests: booted as a session test, on a machine with a screen. NAME.script says what is
# typed and what the pointer does, and when; NAME.expected is the console's output, and the
# pictures that the script takes must be those in NAME/, pixel for pixel (scripts/picture.py).
# A script can begin with "# screen WIDTHxHEIGHT"; otherwise it has 480 x 270 pixels. With a line
# "# disk" it boots from a disk, to a root shell, or with "# accounts" as well to the login; files in
# NAME/files/ are then /test/files/FILE, and with "# packages" those of packages/ are installed. With a line "# sound" it has a sound card.
screen_test() {
    local script=$1
    name=${script%.script}
    modules=()
    while read -r image; do
        path=${image#"$tmp/root"}
        modules+=("${path%.i}=$image")
    done < <(find "$tmp/root" -name '*.i' | sort)
    for program in "$name"/*.i; do
        [ -f "$program" ] || continue
        image=$own/screen-$(basename "$program")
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
            extra+=("/test/$(basename "$program" .i)=$own/screen-$(basename "$program")")
        done
        for file in "$name"/files/*; do
            [ -f "$file" ] || continue
            extra+=("/test/files/$(basename "$file")=$file")
        done
        ! grep -q '^# packages$' "$script" || mapfile -t -O "${#extra[@]}" extra < <(packages)
        rm -f "$own/screen-disk"
        truncate -s 64M "$own/screen-disk"
        ./scripts/install.sh "$own/screen-disk" "$tmp/kernel.i" "$tmp/root" "${extra[@]}" ||
            fail "$script has no disk"
        disk=(--disk "$own/screen-disk")
        modules=(/single=/dev/null)
        if grep -q '^# accounts$' "$script"; then
            modules=()
        fi
    fi
    sound=()
    ! grep -q '^# sound$' "$script" || sound=(--sound "$own/sound")
    rm -rf "$own/pictures"
    mkdir "$own/pictures"
    status=0
    timeout 120 "$vm" --deterministic "${disk[@]}" "${sound[@]}" --screen "${size:-480x270}" --script "$script" \
        --pictures "$own/pictures" "$tmp/kernel.i" "${modules[@]}" \
        </dev/null >"$own/out1" 2>"$own/err" || status=$?
    same=1
    for picture in "$name"/*.png "$own/pictures"/*.ppm; do
        picture=$(basename "${picture%.*}")
        python3 scripts/picture.py "$own/pictures/$picture.ppm" "$name/$picture.png" || same=0
    done
    if [ "$status" -ne 0 ] || [ "$same" -eq 0 ] || ! cmp "$own/out1" "$name.expected"; then
        fail "$script: status $status $(cat "$own/err")"
    else
        ok "$script gives the expected pictures"
    fi
}
each screen_test tests/screen/*.script

# The network: two machines joined by a cable that loses and damages frames. This one runs in
# real time, so it isn't the same each time, and only says what went wrong.
truncate -s 64M "$tmp/net-disk"
if ! ./scripts/install.sh "$tmp/net-disk" "$tmp/kernel.i" "$tmp/root"; then
    fail "the network test has no disk"
else
    # At the same time, since they mostly wait
    timeout 600 python3 scripts/ouija_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk" >"$tmp/ouija" 2>&1 &
    ouija=$!
    timeout 200 python3 scripts/ward_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk" >"$tmp/warded" 2>&1 &
    warded=$!
    timeout 300 python3 scripts/six_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk" >"$tmp/six" 2>&1 &
    six=$!
    timeout 200 python3 scripts/sound_test.py >"$tmp/played" 2>&1 &
    played=$!
    ( "$ld" --base "$user_base" tests/tether/knots.i --library userspace/lib/*.i -o "$tmp/knots" &&
        timeout 200 python3 scripts/tether_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk" "$tmp/knots" ) >"$tmp/tied" 2>&1 &
    tied=$!
    timeout 200 python3 scripts/guest_test.py >"$tmp/guests" 2>&1 &
    guests=$!
    timeout 300 python3 scripts/systems_test.py >"$tmp/systems" 2>&1 &
    systems=$!
    timeout 900 python3 scripts/rebirth_test.py "$vm" "$tmp/kernel.i" "$tmp/root" target/debug >"$tmp/reborn" 2>&1 &
    reborn=$!
    timeout 300 python3 scripts/rebirth_box_test.py >"$tmp/reborn-box" 2>&1 &
    reborn_box=$!
    cp "$tmp/net-disk" "$tmp/enlarge-disk"
    timeout 900 python3 scripts/enlarge_test.py "$vm" "$tmp/kernel.i" "$tmp/root" "$tmp/enlarge-disk" >"$tmp/enlarged" 2>&1 &
    enlarged=$!
    if timeout 600 python3 scripts/net_test.py "$vm" "$tmp/kernel.i" "$tmp/net-disk"; then
        ok "two machines talk over a bad network"
    else
        fail "two machines don't talk over a bad network"
    fi
    if wait "$enlarged"; then
        ok "a larger disk: $(tail -n 1 "$tmp/enlarged")"
    else
        fail "a larger disk: $(cat "$tmp/enlarged")"
    fi
    if wait "$reborn"; then
        ok "a new InvisOS, or the old one again: $(tail -n 1 "$tmp/reborn")"
    else
        fail "a new InvisOS: $(tail -n 30 "$tmp/reborn")"
    fi
    if wait "$reborn_box"; then
        ok "the same without Linux: $(tail -n 1 "$tmp/reborn-box")"
    else
        fail "a new InvisOS without Linux: $(tail -n 30 "$tmp/reborn-box")"
    fi
    if wait "$ouija"; then
        ok "two machines use ouija"
    else
        fail "ouija between two machines: $(cat "$tmp/ouija")"
    fi
    if wait "$warded"; then
        ok "the firewall turns away what nobody asked for"
    else
        fail "the firewall: $(cat "$tmp/warded")"
    fi
    if wait "$six"; then
        ok "IPv6, with a router and without"
    else
        fail "IPv6: $(cat "$tmp/six")"
    fi
    if wait "$tied"; then
        ok "programs on two machines are tied together over a bad network"
    else
        fail "tether between two machines: $(cat "$tmp/tied")"
    fi
    if wait "$played"; then
        ok "the sound card: $(tail -n 1 "$tmp/played")"
    else
        fail "the sound card: $(cat "$tmp/played")"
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
