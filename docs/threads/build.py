#!/usr/bin/env python3
"""Builds MANUAL/InvisOS_Threads_and_Futexes.pdf from manual.md, the figures below, and the code itself."""
import html
import re
from pathlib import Path

import markdown
from weasyprint import CSS, HTML

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PDF = ROOT / "MANUAL/InvisOS_Threads_and_Futexes.pdf"
NAVY, LIGHT, GREY, RED, GREEN, GOLD = "#12355b", "#e7eef6", "#566270", "#b3361b", "#2c7a4b", "#fdf3d7"


def text(x, y, words, size=11, fill="#1c2126", anchor="middle", bold=False, mono=False):
    font = "DejaVu Sans Mono" if mono else "Liberation Sans"
    return (f'<text x="{x}" y="{y}" font-family="{font}" font-size="{size}" text-anchor="{anchor}" '
            f'fill="{fill}"{" font-weight=" + chr(34) + "bold" + chr(34) if bold else ""}>{html.escape(words)}</text>')


def box(x, y, w, h, title="", sub="", fill=LIGHT, stroke=NAVY, mono=False, colour="#1c2126"):
    out = f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="4" fill="{fill}" stroke="{stroke}"/>'
    middle = y + h / 2
    if title:
        out += text(x + w / 2, middle + (-2 if sub else 4), title, 11, colour, bold=True, mono=mono)
    if sub:
        out += text(x + w / 2, middle + 12, sub, 9, GREY)
    return out


def arrow(x1, y1, x2, y2, colour=GREY, dashed=False):
    length = ((x2 - x1) ** 2 + (y2 - y1) ** 2) ** .5
    dx, dy = (x2 - x1) / length, (y2 - y1) / length
    bx, by = x2 - 7 * dx, y2 - 7 * dy
    dash = ' stroke-dasharray="5 3"' if dashed else ""
    return (f'<path d="M{x1} {y1}L{bx:.1f} {by:.1f}" stroke="{colour}" stroke-width="1.4" fill="none"{dash}/>'
            f'<path d="M{x2} {y2}L{bx - 3.6 * dy:.1f} {by + 3.6 * dx:.1f}L{bx + 3.6 * dy:.1f} {by - 3.6 * dx:.1f}Z" fill="{colour}"/>')


def svg(w, h, *parts):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{"".join(parts)}</svg>'


def paths():
    return svg(640, 222,
        f'<rect x="4" y="6" width="632" height="118" rx="6" fill="#f7f9fb" stroke="#c5d0db"/>',
        f'<rect x="4" y="140" width="632" height="76" rx="6" fill="{GOLD}" stroke="#d9a521"/>',
        text(14, 23, "PROGRAM", 9, GREY, "start", True), text(14, 157, "KERNEL", 9, GREY, "start", True),
        box(30, 46, 120, 50, "lock_take", "CAS 0 → 1", mono=True), box(262, 40, 116, 62, "", "", "white"),
        text(320, 66, "the word", 11, bold=True), text(320, 84, "0 · 1 · 2", 12, NAVY, mono=True),
        box(490, 46, 120, 50, "lock_free", "XCHG 0", mono=True),
        arrow(150, 71, 262, 71, GREEN), arrow(490, 71, 378, 71, GREEN),
        text(206, 62, "it was free", 9, GREEN), text(434, 62, "nobody waits", 9, GREEN),
        box(30, 164, 120, 40, "wait_word", "sleep while it is 2", "white", mono=True),
        box(490, 164, 120, 40, "wake_word", "everyone, look again", "white", mono=True),
        box(262, 164, 116, 40, "sleepers", "", "white"),
        arrow(90, 96, 90, 164, RED, True), arrow(550, 96, 550, 164, RED, True),
        text(98, 116, "it is taken", 9, RED, "start"), text(542, 116, "it was 2", 9, RED, "end"),
        arrow(150, 184, 262, 184, RED, True), arrow(490, 184, 378, 184, RED, True))


def states(dark=False):
    line = "#c9dbee" if dark else GREY
    red = "#ffb59f" if dark else RED
    green = "#a5e0bb" if dark else GREEN
    def circle(x, n, name):
        return (f'<circle cx="{x}" cy="110" r="34" fill="{"#1d4a7a" if dark else LIGHT}" stroke="{line if dark else NAVY}" stroke-width="1.6"/>'
                + text(x, 115, n, 24, "white" if dark else NAVY, bold=True, mono=True) + text(x, 132, name, 8.5, line))
    def curve(x1, y1, cx, cy, x2, y2, colour, dashed=False):
        dx, dy = x2 - cx, y2 - cy
        n = (dx * dx + dy * dy) ** .5; dx, dy = dx / n, dy / n
        bx, by = x2 - 7 * dx, y2 - 7 * dy
        dash = ' stroke-dasharray="5 3"' if dashed else ""
        return (f'<path d="M{x1} {y1}Q{cx} {cy} {bx:.1f} {by:.1f}" stroke="{colour}" stroke-width="1.5" fill="none"{dash}/>'
                f'<path d="M{x2} {y2}L{bx - 3.8 * dy:.1f} {by + 3.8 * dx:.1f}L{bx + 3.8 * dy:.1f} {by - 3.8 * dx:.1f}Z" fill="{colour}"/>')
    return svg(640, 222, circle(90, "0", "free"), circle(320, "1", "taken"), circle(550, "2", "waiters?"),
        curve(118, 90, 205, 62, 292, 90, green), text(205, 67, "take: CAS 0 → 1", 10, green),
        curve(292, 130, 205, 158, 118, 130, green), text(205, 160, "free: XCHG 0", 10, green),
        curve(348, 90, 435, 62, 522, 90, red, True), text(435, 96, "another comes: XCHG 2,", 10, red),
        text(435, 109, "then wait_word", 10, red),
        curve(540, 144, 320, 250, 98, 144, red, True), text(320, 212, "free: XCHG 0, then wake_word", 10, red),
        curve(82, 76, 320, -40, 540, 76, green), text(320, 13, "take on the slow path: XCHG 2 finds 0", 10, green))


def lost():
    def side(x, good):
        colour = GREEN if good else RED
        a, b = x + 70, x + 230
        rows = [box(x, 6, 300, 20, "wait_word(lock, 2)" if good else "sleep()", fill="#e4f3ea" if good else "#fbe7e1", stroke=colour, mono=True),
                text(a, 44, "A, the owner", 10, bold=True), text(b, 44, "B, wants the lock", 10, bold=True)]
        rows += [f'<path d="M{p} 52V226" stroke="#c5d0db" stroke-width="1.5"/>' for p in (a, b)]
        def step(p, y, words, fill="white", stroke=NAVY):
            return f'<rect x="{p - 66}" y="{y}" width="132" height="22" rx="3" fill="{fill}" stroke="{stroke}"/>' + text(p, y + 14.5, words, 9)
        rows += [step(b, 58, "writes 2: “I will wait”"),
                 f'<rect x="{x + 2}" y="87" width="296" height="62" fill="{GOLD}" opacity=".75"/>', text(b, 121, "its turn is over", 9, GREY),
                 step(a, 92, "frees: the word is 0"), step(a, 120, "wakes: nobody is there")]
        if good:
            rows += [step(b, 158, "kernel: 0 is not 2"), step(b, 188, "returns, and takes it", "#e4f3ea", GREEN), text(x + 150, 240, "B has the lock", 11, GREEN, bold=True)]
        else:
            rows += [step(b, 158, "goes to sleep"), step(b, 188, "sleeps …", "#fbe7e1", RED), text(x + 150, 240, "The lock is free, and B sleeps for ever", 11, RED, bold=True)]
        return "".join(rows)
    return svg(640, 248, side(4, False), side(336, True))


def channel():
    return svg(640, 178, text(160, 14, "Shared memory", 11, bold=True), text(480, 14, "Private memory", 11, bold=True),
        '<path d="M320 4V174" stroke="#c5d0db"/>',
        box(8, 28, 130, 36, "process A", "address 0x800_0000"), box(182, 28, 130, 36, "process B", "address 0x900_0000"),
        box(90, 90, 140, 32, "one frame", ""), arrow(73, 64, 130, 90), arrow(247, 64, 190, 90),
        box(50, 140, 220, 30, "name: the frame's kernel address", "", GOLD, "#d9a521"), arrow(160, 122, 160, 140),
        box(415, 28, 130, 36, "process", "page table P, address U"),
        box(340, 90, 120, 32, "frame, before", ""), box(500, 90, 130, 32, "frame, after a write", "", "white"),
        arrow(455, 64, 410, 90), arrow(505, 64, 555, 90, GREY, True),
        box(370, 140, 220, 30, "name: P × 2²⁸ + U, always the same", "", GOLD, "#d9a521"))


def restart():
    return svg(640, 160, box(6, 20, 110, 44, "SYSCALL", "pc", mono=True), box(156, 20, 130, 44, "compare", "[word] = value?"),
        box(336, 20, 130, 44, "WOULD_BLOCK", "pc goes back by 1", mono=True), box(516, 20, 118, 44, "SLEEPING", "on the channel", GOLD, "#d9a521"),
        arrow(116, 42, 156, 42), arrow(286, 42, 336, 42), arrow(466, 42, 516, 42), text(311, 34, "yes", 9, GREY),
        box(156, 106, 130, 36, "return 0", "", "#e4f3ea", GREEN), arrow(221, 64, 221, 106, GREEN), text(228, 90, "no: it differs", 9, GREEN, "start"),
        f'<path d="M575 64V150H61V72" stroke="{RED}" stroke-width="1.4" stroke-dasharray="5 3" fill="none"/>',
        f'<path d="M61 65L57.4 72H64.6Z" fill="{RED}"/>', text(430, 142, "wake_word: run the same instruction again", 10, RED))


def stacks():
    out = [text(6, 12, "The table, at 0x705_0000", 10, GREY, "start")]
    names = ["71", "72", "−1", "0", "74", "…", "0"]
    for i, n in enumerate(names):
        fill = {"0": "white", "−1": GOLD}.get(n, LIGHT)
        x = 6 + i * 90
        out += [f'<rect x="{x}" y="20" width="84" height="26" fill="{fill}" stroke="{NAVY}"/>', text(x + 42, 37, n, 11, mono=True),
                f'<rect x="{x}" y="78" width="84" height="58" fill="{fill}" stroke="{NAVY}"/>', arrow(x + 42, 46, x + 42, 78, "#9db4cc"),
                text(x + 42, 102, "…" if n == "…" else f"stack {i if i < 5 else 47}", 10),
                text(x + 42, 117, {"0": "free", "−1": "claimed", "…": ""}.get(n, "in use"), 9, GREY)]
    out += [text(6, 152, "0xe00_0000", 9, GREY, "start", mono=True), text(630, 152, "0xec0_0000", 9, GREY, "end", mono=True),
            text(320, 152, "48 × 256 KiB, side by side", 9, GREY),
            text(6, 176, "Inside one: grows down, towards lower addresses ←", 9.5, GREY, "start"),
            f'<rect x="6" y="184" width="624" height="26" fill="white" stroke="{NAVY}"/>',
            f'<rect x="430" y="184" width="100" height="26" fill="{LIGHT}" stroke="{NAVY}"/>', text(480, 201, "function", 10),
            f'<rect x="530" y="184" width="100" height="26" fill="{LIGHT}" stroke="{NAVY}"/>', text(580, 201, "argument", 10),
            text(218, 201, "free", 10, GREY), text(430, 223, "sp = end − 16", 9, RED, mono=True), text(630, 223, "end", 9, GREY, "end", mono=True)]
    return svg(640, 228, *out)


FIGURES = dict(paths=paths, states=states, lost=lost, channel=channel, restart=restart, stacks=stacks)


def colour(code, language):
    """The code as HTML, with comments, labels, atomic instructions and calls set apart."""
    out = []
    for line in code.split("\n"):
        if language == "c":
            body, mark, comment = line.partition("//")
            words = r"\b(static|void|int|long|while|for|if|return|enum|struct|double|char|const)\b"
            special = r"\b(atomic_\w+|futex_wait|futex_wake|cmpxchg|xchg|FUTEX_\w+)\b"
        elif language == "veil":
            body, mark, comment = line.partition("vvv")
            words = r"\b(ghost|glimpse|haunt|while|isnt|is|as|under)\b"
            special = r"\b(wait_word|wake_word|wait_for|wakeup|wake_word)\b"
        else:
            body, mark, comment = line.partition(";")
            words = r"^(\s+[A-Z][A-Z0-9_]+)\b"
            special = r"\b(ATOMIC_\w+|wait_word|wake_word)\b"
        body = html.escape(body, quote=False)
        if language == "iasm":
            body = re.sub(r"^(\w+:)", r'<span class="l">\1</span>', body)
        body = re.sub(special, "\0\\1\1", body)
        if "\0ATOMIC" not in body:
            body = re.sub(words, r'<span class="k">\1</span>', body)
        body = body.replace("\0", '<span class="a">').replace("\1", "</span>")
        out.append(body + (f'<span class="c">{html.escape(mark + comment, quote=False)}</span>' if mark else ""))
    return out


def block(code, language, kind="", numbers=False):
    lines = colour(code.rstrip("\n"), language)
    if numbers:
        lines = [f'<span class="n">{i:3}</span>  {line}' for i, line in enumerate(lines, 1)]
    return f'<pre class="{kind}"><code>' + "\n".join(lines) + "</code></pre>"


def main():
    source, kept = (HERE / "manual.md").read_text(), []
    recipes = dict(re.findall(r"; #(\w+)\n(.*?)(?=; #|\Z)", (HERE / "lab/recipes.inc").read_text(), re.S))

    def keep(made):
        kept.append(made)
        return f"\n\nKEPT{len(kept) - 1}END\n\n"

    def figure(match):
        name, caption = match.groups()
        return keep(f"<figure>{FIGURES[name]()}<figcaption>{html.escape(caption)}</figcaption></figure>")

    source = re.sub(r"\{\{figure:(\w+)\|(.*?)\}\}", figure, source)
    source = re.sub(r"\{\{recipe:(\w+)\}\}", lambda m: keep(block(recipes[m.group(1)], "iasm")), source)
    source = source.replace("{{listing}}", keep(block((ROOT / "userspace/lib/threads.iasm").read_text(), "iasm", "long", True)))
    source = source.replace("{{clab}}", keep(block((HERE / "lab/futex.c").read_text(), "c", "long")))
    source = re.sub(r"```(\w+)\n(.*?)```", lambda m: keep(block(m.group(2), m.group(1))), source, flags=re.S)
    body = markdown.markdown(source, extensions=["extra", "sane_lists", "toc"], output_format="html")
    body = re.sub(r"<p>KEPT(\d+)END</p>", lambda m: kept[int(m.group(1))], body)
    assert "{{" not in re.sub(r"<pre.*?</pre>", "", body, flags=re.S) and "KEPT" not in body
    missing = set(re.findall(r'href="#([^"]+)"', body)) - set(re.findall(r'id="([^"]+)"', body))
    assert not missing, missing

    contents, state = [], [0, 0]

    def heading(match):
        level, attributes, title = match.groups()
        appendix = "appendix" in attributes
        if level == "1":
            state[:] = [state[0] + 1, 0]
            shown = "" if appendix else str(state[0])
        else:
            state[1] += 1
            shown = "" if title in ("The calls", "Words", "Sources") else f"{state[0]}.{state[1]}"
        anchor = re.search(r'id="([^"]+)"', attributes).group(1)
        number = f'<span class="number">{shown}</span> ' if shown else ""
        contents.append(f'<li class="level{level}"><a href="#{anchor}">{number}{title}</a></li>')
        return f"<h{level}{attributes}>{number}{title}</h{level}>"

    body = re.sub(r"<h([12])( [^>]*)>(.*?)</h\1>", heading, body)
    cover = ('<section class="cover"><p class="mark">threads.iasm</p><h1 class="title">Threads and<br>Futexes</h1>'
             "<p>How a thread waits without wasting anything, from one word of memory to the kernel and back, in InvisOS</p>"
             f'{states(True)}<p class="status">A companion to the InvisOS Manual<br>With measurements on InvisOS and Linux, and recipes tested on the VM</p></section>')
    page = (f'<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Threads and Futexes in InvisOS</title></head><body>{cover}'
            f'<nav><h1 id="contents">Contents</h1><ul>{"".join(contents)}</ul></nav>{body}</body></html>')
    HTML(string=page, base_url=str(HERE)).write_pdf(PDF, stylesheets=[CSS(HERE / "style.css")])
    print(f"built: {PDF.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
