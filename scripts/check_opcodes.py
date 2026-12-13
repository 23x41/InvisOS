#!/usr/bin/env python3
"""Validate opcodes.yaml: alphabet, category ranges and any assigned opcodes."""
import sys
from pathlib import Path

import yaml

FIELDS = {"code", "mnemonic", "category", "operands", "privileged", "summary"}
CODEPOINTS = [0x200B, 0x200C, 0x200D]
GROUP_LENGTH = 4
PAGE_SIZE = len(CODEPOINTS) ** GROUP_LENGTH - 1  # 80; the last group is the extension prefix
OPCODE_COUNT = 2 * PAGE_SIZE  # 160
OPERANDS = {"reg", "num", "label"}


def problems(table):
    if [c["codepoint"] for c in table["alphabet"]] != CODEPOINTS:
        yield "alphabet does not match docs/PLAN.md section 16"
    if [c["digit"] for c in table["alphabet"]] != list(range(len(CODEPOINTS))):
        yield "alphabet digits must be 0-2 in order"

    expected = 0
    for cat in table["categories"]:
        if cat["first"] != expected or cat["last"] < cat["first"]:
            yield f"category {cat['id']}: gap, overlap or reversed range"
        expected = cat["last"] + 1
    if expected != OPCODE_COUNT:
        yield f"categories cover 0-{expected - 1}, expected 0-{OPCODE_COUNT - 1}"

    categories = {c["id"]: c for c in table["categories"]}
    codes, names = set(), set()
    for op in table["opcodes"]:
        label = op.get("mnemonic", op)
        if set(op) != FIELDS:
            yield f"{label}: fields must be exactly {sorted(FIELDS)}"
            continue
        cat = categories.get(op["category"])
        if cat is None:
            yield f"{label}: unknown category {op['category']}"
        elif not cat["first"] <= op["code"] <= cat["last"]:
            yield f"{label}: code {op['code']} is outside category {cat['id']}"
        if op["code"] == 0:
            yield f"{label}: code 0 must stay unassigned"
        if not set(op["operands"]) <= OPERANDS:
            yield f"{label}: operand kinds must be from {sorted(OPERANDS)}"
        if op["code"] in codes:
            yield f"{label}: duplicate code {op['code']}"
        if op["mnemonic"] in names:
            yield f"{label}: duplicate mnemonic"
        codes.add(op["code"])
        names.add(op["mnemonic"])


def main():
    path = Path(__file__).resolve().parent.parent / "opcodes.yaml"
    table = yaml.safe_load(path.read_text(encoding="utf-8"))
    found = list(problems(table))
    for problem in found:
        print(f"opcodes.yaml: {problem}", file=sys.stderr)
    if not found:
        print(f"opcodes.yaml: ok ({len(table['opcodes'])} of {OPCODE_COUNT} opcodes assigned)")
    return bool(found)


if __name__ == "__main__":
    sys.exit(main())
