#!/usr/bin/env bash
# Unit tests, then golden-file tests, then the acceptance programs.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --quiet --workspace --locked --offline
cargo build --quiet --workspace --locked --offline

asm=target/debug/invis-asm
ld=target/debug/invis-ld
vm=target/debug/invis-vm
dbg=target/debug/invis-dbg
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0
passed=0

ok() { passed=$((passed + 1)); echo "ok: $1"; }
fail() { failed=$((failed + 1)); echo "FAILED: $1" >&2; }

# Every .iasm must produce its committed .invis, and survive disassembly.
while read -r source; do
    invis=${source%.iasm}.invis
    if "$asm" "$source" -o "$tmp/new.invis" && cmp "$tmp/new.invis" "$invis"; then
        ok "$source assembles to $invis"
    else
        fail "$source does not match $invis (run make invis if the change is intended)"
        continue
    fi
    if "$asm" -d "$invis" >"$tmp/again.iasm" &&
        "$asm" "$tmp/again.iasm" -o "$tmp/again.invis" && cmp "$tmp/again.invis" "$invis"; then
        ok "$invis survives disassembly"
    else
        fail "$invis changes when disassembled and reassembled"
    fi
done < <(find kernel drivers userspace tests -name '*.iasm' | sort)

# An .invis file holds nothing but the three characters.
while read -r invis; do
    if python3 -c 'import sys; sys.exit(bool(set(open(sys.argv[1], encoding="utf-8", newline="").read()) - set(map(chr, (0x200B, 0x200C, 0x200D)))))' "$invis"; then
        ok "$invis is fully invisible"
    else
        fail "$invis contains other characters"
    fi
    [ -f "${invis%.invis}.iasm" ] || fail "$invis has no .iasm"
done < <(find kernel drivers userspace tests -name '*.invis' | sort)

# NAME.expected holds the exact output of a program that must exit 0.
# NAME.trap holds the message of a program that must trap (status 70).
# A directory NAME/ holds modules that are linked into one program.
for program in tests/acceptance/*.invis tests/acceptance/*/; do
    name=${program%.invis}
    name=${name%/}
    if [ -d "$program" ]; then
        if ! "$ld" "$program"*.invis -o "$tmp/image.invis"; then
            fail "$program does not link"
            continue
        fi
        run=$tmp/image.invis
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

# Debugger sessions: NAME.commands is typed while debugging tests/acceptance/NAME.invis,
# and NAME.session is the exact result. NAME.reveal is the result of --reveal.
for commands in tests/debugger/*.commands; do
    name=$(basename "$commands" .commands)
    if timeout 10 "$dbg" "tests/acceptance/$name.invis" <"$commands" >"$tmp/out" &&
        diff "$tmp/out" "tests/debugger/$name.session"; then
        ok "$commands"
    else
        fail "$commands"
    fi
done
for expected in tests/debugger/*.reveal; do
    name=$(basename "$expected" .reveal)
    if "$dbg" --reveal "tests/acceptance/$name.invis" >"$tmp/out" && diff "$tmp/out" "$expected"; then
        ok "$expected"
    else
        fail "$expected"
    fi
done

echo "test: $passed passed, $failed failed"
[ "$failed" -eq 0 ]
