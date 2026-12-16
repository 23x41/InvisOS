#!/usr/bin/env python3
"""Check syscalls.yaml and write the files made from it:

  include/syscalls.inc         SYS_, errno, signal and other numbers, for the kernel and programs
  kernel/syscall_table.inc     the kernel's dispatcher, for the calls built so far
  userspace/lib/calls.iasm     a function for each call built so far, for programs
  userspace/lib/errors.iasm    what each error number means, for programs

With --check, only report whether those files are current.
"""
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
HEADER = "; Generated from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.\n"


def fail(message):
    sys.exit(f"syscalls.yaml: {message}")


def load():
    data = yaml.safe_load((ROOT / "syscalls.yaml").read_text())
    groups = {g["id"]: g for g in data["groups"]}
    built = data["built"]
    seen_numbers, seen_names = set(), set()
    for call in data["calls"]:
        number, name, group = call["number"], call["name"], call["group"]
        if group not in groups:
            fail(f"{name}: no group {group}")
        if not groups[group]["first"] <= number <= groups[group]["last"]:
            fail(f"{name}: {number} is outside group {group}")
        if number in seen_numbers or name in seen_names:
            fail(f"{name} {number} is not unique")
        if not name.isidentifier() or name != name.lower():
            fail(f"{name}: names are lower case")
        if call["phase"] not in range(2, 6):
            fail(f"{name}: phase {call['phase']}")
        if len(call["args"]) > 6:
            fail(f"{name}: more than six arguments")
        seen_numbers.add(number)
        seen_names.add(name)
    for kind in ("errors", "signals"):
        numbers = [e["number"] for e in data[kind]]
        if len(set(numbers)) != len(numbers) or not all(0 < n < 64 for n in numbers):
            fail(f"{kind}: numbers must be unique and 1-63")
    names = [name for group in data["constants"] for name in group["values"]]
    if len(set(names)) != len(names):
        fail("constants: names must be unique")
    early = data["early"]
    if unknown := set(early) - seen_names:
        fail(f"early: no call {', '.join(unknown)}")
    for call in data["calls"]:
        call["built"] = call["phase"] <= built or call["name"] in early
    return data


def include(data):
    out = [HEADER, "; System calls: number in r0, arguments in r1-r6, result in r0.\n"]
    for call in data["calls"]:
        args = ", ".join(call["args"]) or "-"
        out.append(f".equ SYS_{call['name'].upper()}, {call['number']}".ljust(32)
                   + f"; ({args}) phase {call['phase']}\n")
    out.append("\n; Errors: a failing call returns minus one of these.\n")
    for error in data["errors"]:
        out.append(f".equ {error['name']}, {error['number']}".ljust(32) + f"; {error['summary']}\n")
    out.append("\n; Signals\n")
    for signal in data["signals"]:
        out.append(f".equ {signal['name']}, {signal['number']}".ljust(32)
                   + f"; {signal['summary']}; default: {signal['default']}\n")
    ignored = sum(1 << s["number"] for s in data["signals"] if s["default"] == "ignore")
    known = sum(1 << s["number"] for s in data["signals"])
    out.append(f".equ SIGNALS_KNOWN, {known:#x}".ljust(32) + "; one bit per signal number\n")
    out.append(f".equ SIGNALS_IGNORED, {ignored:#x}".ljust(32) + "; ignored by default\n")
    for group in data["constants"]:
        out.append(f"\n; {group['title']}\n")
        for name, value in group["values"].items():
            shown = f"{value:#x}" if value > 255 else value
            out.append(f".equ {name}, {shown}\n")
    return "".join(out)


def table(data):
    calls = [c for c in data["calls"] if c["built"]]
    out = [HEADER, f"; Included by kernel/syscall.iasm: jumps to sys_NAME for each call built so\n"
           f"; far, with the call's number in r9, or to sys_none for any other.\n\n"]
    names = [f"sys_{c['name']}" for c in calls]
    for i in range(0, len(names), 6):
        out.append("    .extern " + ", ".join(names[i:i + 6]) + "\n")
    out.append("\nsyscall_dispatch:\n")
    for call in calls:
        out.append(f"    CMPI r9, SYS_{call['name'].upper()}\n    JZ sys_{call['name']}\n")
    out.append("    JMP sys_none\n")
    return "".join(out)


def wrappers(data):
    calls = [c for c in data["calls"] if c["built"]]
    out = [HEADER, "; One function per system call built so far, named after the call. Arguments\n"
           "; go in r1-r6 as for the call itself; the result comes back in r0. Changes only r0.\n\n"]
    names = [c["name"] for c in calls]
    for i in range(0, len(names), 8):
        out.append("    .global " + ", ".join(names[i:i + 8]) + "\n")
    out.append("    .include \"../../include/syscalls.inc\"\n")
    for call in calls:
        args = ", ".join(call["args"])
        out.append(f"\n; {call['name']}({args}): {call['summary']}\n")
        out.append(f"{call['name']}:\n    LIT r0, SYS_{call['name'].upper()}\n    SYSCALL\n    RET\n")
    return "".join(out)


def error_texts(data):
    out = [HEADER, "; What went wrong, in words.\n\n    .include \"../../include/syscalls.inc\"\n"
           "    .global error_text\n\n"
           "; error_text(r1 = errno) -> r0 = a .string for it.\nerror_text:\n"]
    for error in data["errors"]:
        name = error["name"]
        out.append(f"    LEA r0, text_{name.lower()}\n    CMPI r1, {name}\n    JZ text_found\n")
    out.append("    LEA r0, text_unknown\ntext_found:\n    RET\n\n")
    for error in data["errors"]:
        text = error["summary"][0].lower() + error["summary"][1:]
        out.append(f"text_{error['name'].lower()}: .string \"{text}\"\n")
    out.append("text_unknown: .string \"it failed\"\n")
    return "".join(out)


def main():
    data = load()
    files = {ROOT / "include/syscalls.inc": include(data),
             ROOT / "kernel/syscall_table.inc": table(data),
             ROOT / "userspace/lib/calls.iasm": wrappers(data),
             ROOT / "userspace/lib/errors.iasm": error_texts(data)}
    if sys.argv[1:] == ["--check"]:
        stale = [str(p.relative_to(ROOT)) for p, text in files.items()
                 if not p.exists() or p.read_text() != text]
        if stale:
            sys.exit(f"stale: {', '.join(stale)} (run make invis)")
        print("syscalls: generated files are current")
        return
    for path, text in files.items():
        path.write_text(text)
        print(f"generated: {path.relative_to(ROOT)}")


main()
