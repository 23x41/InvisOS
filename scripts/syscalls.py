#!/usr/bin/env python3
"""Check syscalls.yaml and write the files made from it and from opcodes.yaml:

  include/syscalls.inc         SYS_, errno, signal and other numbers, for the kernel and programs
  kernel/syscall_table.inc     the kernel's dispatcher, for the calls built so far
  userspace/lib/calls.iasm     a function for each call built so far, for programs
  userspace/lib/errors.veil    what each error number means, for programs, invisible like all Veil
  userspace/lib/opcodes.veil   the opcode table, for InvisOS's own assembler
  userspace/lib/invisfs.veil   the numbers of include/invisfs.inc, for mkfs and fsck
  userspace/lib/numbers.veil   the numbers of errors, signals and the rest, for the kernel and programs
  userspace/lib/calls.veil     the calls for programs in Veil, with those numbers; invisible like all Veil

With --check, only report whether those files are current.
"""
import sys
from pathlib import Path

import yaml

import veil

ROOT = Path(__file__).resolve().parent.parent
# What the arguments of calls are in Veil, if not numbers: by name, or call and name. A call
# that fills a buffer may fill a veiled one.
TYPES = {"path": "many byte", "old": "many byte", "target": "many byte", "buffer": "many byte",
         "argv": "many many byte", "envp": "many many byte", "fds": "many number",
         "rename new": "many byte", "link new": "many byte", "unload_module name": "many byte", "mount device": "many byte",
         "wait status": "many number", "getgroups buffer": "many number",
         "setgroups buffer": "many number", "stat buffer": "Status", "fstat buffer": "Status", "statfs buffer": "Floor",
         "read buffer": "veiled many byte", "receive buffer": "veiled many byte",
         "recvfrom buffer": "veiled many byte"}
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
    for kind, most in (("errors", 255), ("signals", 63)):  # signals are bits in a word
        numbers = [e["number"] for e in data[kind]]
        if len(set(numbers)) != len(numbers) or not all(0 < n <= most for n in numbers):
            fail(f"{kind}: numbers must be unique and 1-{most}")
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
    known, ignored = signal_masks(data)
    out.append(f".equ SIGNALS_KNOWN, {known:#x}".ljust(32) + "; one bit per signal number\n")
    out.append(f".equ SIGNALS_IGNORED, {ignored:#x}".ljust(32) + "; ignored by default\n")
    for group in data["constants"]:
        out.append(f"\n; {group['title']}\n")
        for name, value in group["values"].items():
            shown = f"{value:#x}" if value > 255 else value
            out.append(f".equ {name}, {shown}\n")
    return "".join(out)


def table(data):
    calls = {c["number"]: f"sys_{c['name']}" for c in data["calls"] if c["built"]}
    out = [HEADER, "; Included by kernel/entry.iasm: jumps to sys_NAME for each call built so\n"
           "; far, with the call's number in r9, or to sys_none for any other. Changes r7 and r8.\n\n"]
    names = list(calls.values())
    for i in range(0, len(names), 6):
        out.append("    .extern " + ", ".join(names[i:i + 6]) + "\n")
    out.append(f"""
syscall_dispatch:
    CMPI r9, {max(calls)}
    JA sys_none
    LEA r7, call_0              ; every jump takes as much room as the first
    LEA r8, call_1
    SUB r8, r8, r7
    MUL r8, r8, r9
    ADD r8, r8, r7
    JMPR r8
call_0:
    JMP sys_none
call_1:
""")
    out += [f"    JMP {calls.get(n, 'sys_none')}\n" for n in range(1, max(calls) + 1)]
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
    out = ["grave 0x700_2000\nvvv Made from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.\n\n"
           "vvv What went wrong, in words: a carved text\nghost error_text number\n"]
    for error in data["errors"]:
        text = error["summary"][0].lower() + error["summary"][1:]
        out.append(f"    glimpse number is {error['number']}\n        > carved \"{text}\"\n")
    out.append("    > carved \"it failed\"\n")
    return veil.hide("".join(out))


def opcodes():
    """The opcode table, for the assembler that runs inside InvisOS."""
    out = ["vvv Made from opcodes.yaml by scripts/syscalls.py. Do not edit: run make invis.\n\n"
           "vvv The program has this ghost. kinds has a letter for each operand: a register, a number\n"
           "vvv or a label.\nbeyond opcode name as many byte, code, kinds as many byte\n\n"
           "vvv Calls it for every instruction.\nghost all_opcodes\n"]
    for op in yaml.safe_load((ROOT / "opcodes.yaml").read_text())["opcodes"]:
        kinds = "".join(kind[0] for kind in op["operands"])
        out.append(f"    opcode \"{op['mnemonic']}\", {op['code']}, \"{kinds}\"\n")
    return veil.hide("".join(out))


def disk_layout():
    """The numbers of include/invisfs.inc, for mkfs and fsck."""
    out = ["vvv Made from include/invisfs.inc by scripts/syscalls.py. Do not edit: run make invis.\n\n"]
    for line in (ROOT / "include/invisfs.inc").read_text().splitlines():
        if line.startswith(".equ "):
            name, value = line.split(";")[0][5:].split(",")
            out.append(f"carved {name.strip()} {value.strip()}\n")
    return veil.hide("".join(out))


def signal_masks(data):
    """One bit per signal: those there are, and those ignored by default."""
    return (sum(1 << s["number"] for s in data["signals"]),
            sum(1 << s["number"] for s in data["signals"] if s["default"] == "ignore"))


def veil_numbers(data):
    out = ["vvv Made from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.\n\n"]
    for kind in "errors", "signals":
        out += [f"carved {e['name']} {e['number']}\n" for e in data[kind]]
    known, ignored = signal_masks(data)
    out += [f"carved SIGNALS_KNOWN {known:#x}\n", f"carved SIGNALS_IGNORED {ignored:#x}\n"]
    for group in data["constants"]:
        out += [f"carved {name} {value}\n" for name, value in group["values"].items()]
    out.append("\nvvv What stat fills in\nshape Status\n")
    status = next(g["values"] for g in data["constants"] if "STAT_MODE" in g["values"])
    out += [f"    {name[5:].lower()}\n" for name in status if name != "STAT_BYTES"]
    out.append("\nvvv What statfs fills in\nshape Floor\n")
    floor = next(g["values"] for g in data["constants"] if "FS_BLOCKS" in g["values"])
    out += [f"    {name[3:].lower()}\n" for name in floor if name != "FS_BYTES"]
    out.append("\nvvv What list_processes fills in for each process\nshape Wraith\n")
    wraith = next(g["values"] for g in data["constants"] if "WRAITH_ID" in g["values"])
    names = list(wraith)[:list(wraith).index("WRAITH_NAME")]
    out += [f"    {name[7:].lower()}\n" for name in names]
    out.append("    hollow name WRAITH_NAME_ROOM\n")
    return veil.hide("".join(out))


def veil_calls(data):
    out = ["vvv Made from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.\n\nsummon numbers\n\n"]
    for call in data["calls"]:
        if not call["built"] or call["name"] == "times":  # a word of Veil
            continue
        args = []
        for arg in call["args"]:
            kind = TYPES.get(f"{call['name']} {arg}", TYPES.get(arg))
            if arg == "length" and arg == call["args"][-1] and args and args[-1].startswith("buffer as "):
                kind = "length"
            name = "bits" if arg == "mask" else arg  # mask is a word of Veil
            args.append(f"{name} as {kind}" if kind else name)
        out.append(f"beyond {call['name']} {', '.join(args)}".rstrip() + "\n")
    return veil.hide("".join(out))


def main():
    data = load()
    files = {ROOT / "include/syscalls.inc": include(data),
             ROOT / "kernel/syscall_table.inc": table(data),
             ROOT / "userspace/lib/calls.iasm": wrappers(data),
             ROOT / "userspace/lib/errors.veil": error_texts(data),
             ROOT / "userspace/lib/opcodes.veil": opcodes(),
             ROOT / "userspace/lib/invisfs.veil": disk_layout(),
             ROOT / "userspace/lib/numbers.veil": veil_numbers(data),
             ROOT / "userspace/lib/calls.veil": veil_calls(data)}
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
