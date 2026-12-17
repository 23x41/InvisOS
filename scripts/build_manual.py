#!/usr/bin/env python3
"""Build MANUAL/InvisOS_Manual.pdf from the chapters in docs/manual/.

With --check, only report whether the PDF was built from the current sources.
Checking needs PyYAML; building also needs Python-Markdown and WeasyPrint.

A chapter can pull in text that lives elsewhere, so that no fact is copied by hand:
  {{file:PATH}}            a whole file, as it is, or Veil in readable form
  {{section:PATH#TITLE}}   one `##` section of a Markdown file, without its heading
  {{doc:PATH}}             a Markdown file without its title
  {{figure:NAME|CAPTION}}  docs/manual/figures/NAME.svg
  {{opcode-table}} {{free-codes}} {{assigned}} {{free}} {{running}} {{phase}}
  {{syscall-table}} {{error-table}} {{signal-table}} {{constant-tables}} {{syscalls-built}} {{syscalls-listed}}
"""
import argparse
import hashlib
import html
import re
import sys
from datetime import date
from pathlib import Path

import yaml

import veil

ROOT = Path(__file__).resolve().parent.parent
MANUAL = ROOT / "docs/manual"
PDF = ROOT / "MANUAL/InvisOS_Manual.pdf"
STAMP = b"% InvisOS manual sources: "
DIRECTIVE = re.compile(r"\{\{([a-z-]+)(?::([^}|]+))?(?:\|([^}]*))?\}\}")
FENCE = re.compile(r"^\s*```")


def read(path):
    text = (ROOT / path).read_text(encoding="utf-8")
    return veil.show(text) if path.endswith(".veil") else text


def opcodes():
    return yaml.safe_load(read("opcodes.yaml"))


def running():
    """Mnemonics that the VM's core handles."""
    return set(re.findall(r"\bop::([A-Z0-9_]+)", read("crates/invis-vm/src/lib.rs")))


def free_codes():
    used = {op["code"] for op in opcodes()["opcodes"]} | {0}
    return [code for code in range(160) if code not in used]


def symbols(group):
    return "".join("<v>"[group // place % 3] for place in (27, 9, 3, 1))


def opcode_table():
    table, runs, out = opcodes(), running(), []
    for category in table["categories"]:
        out += [f"## {category['title']} ({category['first']}–{category['last']})", ""]
        out += ["| Code | Groups | Instruction | Runs | Summary |", "| --- | --- | --- | --- | --- |"]
        for op in table["opcodes"]:
            if op["category"] != category["id"]:
                continue
            code = op["code"]
            groups = symbols(code) if code < 80 else f"{symbols(80)} {symbols(code - 80)}"
            name = f"`{op['mnemonic']}` {', '.join(op['operands'])}".strip()
            kernel = " **K**" if op["privileged"] else ""
            yes = "yes" if op["mnemonic"] in runs else "–"
            out.append(f"| {code} | `{groups}` | {name}{kernel} | {yes} | {op['summary']} |")
        out.append("")
    return "\n".join(out)


def syscalls():
    data = yaml.safe_load(read("syscalls.yaml"))
    for call in data["calls"]:
        call["built"] = call["phase"] <= data["built"] or call["name"] in data["early"]
    return data


def syscall_table():
    table, out = syscalls(), []
    for group in table["groups"]:
        out += [f"## {group['title']} ({group['first']}–{group['last']})", ""]
        out += ["| Number | Call | Phase | Summary |", "| --- | --- | --- | --- |"]
        for call in table["calls"]:
            if call["group"] != group["id"]:
                continue
            built = "**built**" if call["built"] else str(call["phase"])
            args = ", ".join(call["args"])
            out.append(f"| {call['number']} | `{call['name']}`({args}) | {built} | {call['summary']} |")
        out.append("")
    return "\n".join(out)


def error_table():
    out = ["| Number | Name | Meaning |", "| --- | --- | --- |"]
    out += [f"| {e['number']} | `{e['name']}` | {e['summary']} |" for e in syscalls()["errors"]]
    return "\n".join(out)


def constant_tables():
    out = []
    for group in syscalls()["constants"]:
        out += [f"**{group['title']}:**", "", "| Name | Value |", "| --- | --- |"]
        out += [f"| `{name}` | {value if value < 1000 else hex(value)} |"
                for name, value in group["values"].items()]
        out.append("")
    return "\n".join(out)


def signal_table():
    out = ["| Number | Name | Without a handler | Meaning |", "| --- | --- | --- | --- |"]
    out += [f"| {s['number']} | `{s['name']}` | {'ends the process' if s['default'] == 'end' else 'ignored'}"
            f" | {s['summary']} |" for s in syscalls()["signals"]]
    return "\n".join(out)


def phase():
    """The first phase with an unticked box."""
    for part in read("docs/ROADMAP.md").split("\n## ")[1:]:
        if "- [ ]" in part:
            return part.split("\n")[0].split(" (")[0]
    return "all phases are done"


def tidy(text, deeper):
    """Set ticked boxes and recommendations apart, and lower headings by `deeper` levels."""
    out, fenced = [], False
    for line in text.split("\n"):
        if FENCE.match(line):
            fenced = not fenced
        elif not fenced:
            if line.startswith("#"):
                line = "#" * deeper + line
            line = line.replace("- [x] ", "- ☑ ").replace("- [ ] ", "- ☐ ")
            if line.startswith("**Recommend:**"):
                out.append("")
        out.append(line)
    return "\n".join(out).strip()


def expand_one(match):
    name, argument, caption = match.groups()
    if name == "file":
        return read(argument).rstrip("\n")
    if name == "doc":
        return tidy(read(argument).split("\n", 1)[1], 0)
    if name == "section":
        path, title = argument.split("#")
        parts = {p.split("\n", 1)[0]: p.split("\n", 1)[1] for p in read(path).split("\n## ")[1:]}
        return tidy(parts[title], 1)
    if name == "figure":
        svg = read(f"docs/manual/figures/{argument}.svg").strip()
        return f"<figure>\n{svg}\n<figcaption>{html.escape(caption)}</figcaption>\n</figure>"
    values = {
        "opcode-table": opcode_table,
        "free-codes": lambda: ", ".join(map(str, free_codes())),
        "assigned": lambda: len(opcodes()["opcodes"]),
        "free": lambda: len(free_codes()),
        "running": lambda: len(running()),
        "phase": phase,
        "syscall-table": syscall_table,
        "error-table": error_table,
        "signal-table": signal_table,
        "constant-tables": constant_tables,
        "syscalls-built": lambda: sum(c["built"] for c in syscalls()["calls"]),
        "syscalls-listed": lambda: len(syscalls()["calls"]),
    }
    return str(values[name]())


def sources():
    """The chapters in order, with everything pulled in."""
    chapters = sorted(MANUAL.glob("[0-9a-z]*-*.md"))
    return [(p.stem, DIRECTIVE.sub(expand_one, p.read_text(encoding="utf-8"))) for p in chapters]


def fingerprint(chapters):
    digest = hashlib.sha256()
    for text in [read("docs/manual/style.css"), Path(__file__).read_text(encoding="utf-8")]:
        digest.update(text.encode() + b"\0")
    for name, text in chapters:
        digest.update(f"{name}\0{text}\0".encode())
    return digest.hexdigest()


def number_headings(body):
    """Number chapters and sections, and collect them for the contents."""
    contents, state = [], {"chapter": 0, "appendix": 0, "section": 0, "label": ""}

    def heading(match):
        level, attributes, title = match.groups()
        if level == "1":
            state["section"] = 0
            if 'class="appendix"' in attributes:
                state["appendix"] += 1
                state["label"] = chr(64 + state["appendix"])
                shown = f"Appendix {state['label']}"
            else:
                state["chapter"] += 1
                state["label"] = shown = str(state["chapter"])
        else:
            state["section"] += 1
            shown = f"{state['label']}.{state['section']}"
        anchor = re.search(r'id="([^"]+)"', attributes).group(1)
        contents.append((level, anchor, shown, title))
        return f'<h{level}{attributes}><span class="number">{shown}</span> {title}</h{level}>'

    body = re.sub(r"<h([12])( [^>]*)>(.*?)</h\1>", heading, body)
    rows = "\n".join(
        f'<li class="level{level}"><a href="#{anchor}"><span class="number">{shown}</span> {title}</a></li>'
        for level, anchor, shown, title in contents
    )
    return body, f'<nav><h1 class="contents" id="contents">Contents</h1><ul>{rows}</ul></nav>'


def page(chapters):
    import markdown

    # Markdown would break up the figures, so put them in afterwards.
    figures = []

    def keep(match):
        figures.append(match.group(0))
        return f"FIGURE{len(figures) - 1}END"

    text = "\n\n".join(text for _, text in chapters)
    text = re.sub(r"<figure>.*?</figure>", keep, text, flags=re.S)
    body = markdown.markdown(text, extensions=["extra", "sane_lists", "toc"], output_format="html")
    body = re.sub(r"<p>FIGURE(\d+)END</p>", lambda m: figures[int(m.group(1))], body)
    if "{{" in body or re.search(r"FIGURE\d+END", body):
        sys.exit("build_manual: a directive was not expanded")
    ids = set(re.findall(r'id="([^"]+)"', body))
    missing = sorted(set(re.findall(r'href="#([^"]+)"', body)) - ids)
    if missing:
        sys.exit(f"build_manual: links to missing headings: {', '.join(missing)}")

    body, contents = number_headings(body)
    today = date.today().isoformat()
    cover = (
        '<section class="cover"><p class="mark">&lt; v &gt;</p><h1 class="title">InvisOS Manual</h1>'
        "<p>An operating system written in a language you can’t see</p>"
        f'<p class="status">Built {today}<br>Phase in progress or next: {html.escape(phase())}</p></section>'
    )
    return (
        '<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>InvisOS Manual</title>'
        f'<meta name="author" content="The InvisOS project"><meta name="dcterms.created" content="{today}">'
        f"</head><body>{cover}{contents}{body}</body></html>"
    )


def check(stamp):
    if not PDF.exists():
        return f"{PDF.relative_to(ROOT)} is missing"
    last = PDF.read_bytes()[-200:].rstrip().split(b"\n")[-1]
    if last != STAMP + stamp.encode():
        return f"{PDF.relative_to(ROOT)} is older than its sources"
    return None


def main():
    parser = argparse.ArgumentParser(description="Build or check the manual.")
    parser.add_argument("--check", action="store_true", help="only check that the PDF is current")
    only_check = parser.parse_args().check
    chapters = sources()
    stamp = fingerprint(chapters)
    if only_check:
        problem = check(stamp)
        if problem:
            print(f"manual: {problem}; run make manual", file=sys.stderr)
        return bool(problem)

    try:
        from weasyprint import CSS, HTML
        document = page(chapters)
    except ImportError as error:
        sys.exit(f"build_manual: {error}; install Python-Markdown and WeasyPrint")
    pdf = HTML(string=document, base_url=str(MANUAL)).write_pdf(stylesheets=[CSS(MANUAL / "style.css")])
    PDF.parent.mkdir(exist_ok=True)
    # Readers ignore a comment after the end of the document.
    PDF.write_bytes(pdf.rstrip(b"\n") + b"\n" + STAMP + stamp.encode() + b"\n")
    print(f"built: {PDF.relative_to(ROOT)}")
    return False


if __name__ == "__main__":
    sys.exit(main())
