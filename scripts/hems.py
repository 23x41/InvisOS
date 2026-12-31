#!/usr/bin/env python3
"""Makes the cases of tests/disk/hems: made-up pages of boxes in boxes, with margins, padding, widths, floats and clear, and
where Chromium puts each picture in them. Run it by hand, only to change them; it needs chromium.

Usage: hems.py DIRECTORY [CASES]

DIRECTORY gets gNN, 25 pages each: %%page and its number, the page, %%rects, then left, top, width and height of each picture. Pictures stand for words too, since the
letters of InvisOS have other sizes. Chromium gets a few rules more, for what InvisOS always does: the margin of the window, four
pixels between lines, and a space that is five wide. Nothing is wider than what it is in: there InvisOS makes it narrower,
since its window doesn't go sideways."""
import html
import json
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

WIDTH = 840
MORE = """<style>html { margin: 8px 12px } body { margin: 0 } body, div { line-height: 0 }
span { font-size: 0; word-spacing: 5px } span img { margin-bottom: 4px }</style>"""


class Page:
    def __init__(self, number):
        self.c = random.Random(number)
        self.pictures = 0
        self.joined = number % 4 == 3

    def img(self, room, about=""):
        self.pictures += 1
        w, h = self.c.randrange(10, max(11, min(int(room), 130))), self.c.randrange(20, 70)
        return f'<img src="x.png" width="{w}" height="{h}" alt=""{about}>'

    def words(self, room):
        c, sides = self.c, ["", "", "", "", ' style="margin-left: 9px"', ' style="margin-left: 2px; margin-right: 6px"', ' style="margin-right: 14px"']
        words = [self.img(min(room, 90) - 14 if room > 40 else room, c.choice(sides) if room > 40 else "") for _ in range(c.randrange(1, 14))]
        if self.joined and room > 100:
            # Floats in the middle of a line, which go beside it if they still fit
            for _ in range(c.randrange(1, 4)):
                words[c.randrange(len(words))] += " " + self.img(min(room / 2, 200), f' style="float: {c.choice(["left", "right"])}; margin: {c.randrange(9)}px"')
        return "<span>" + " ".join(words) + "</span>"

    def length(self, most, room):
        """A length, and how many pixels it is"""
        c = self.c
        n = c.randrange(0, max(1, int(most)))
        return c.choice([(f"{n}px", n), (f"{n}px", n), (f"{n / 16:.3f}em", n), (f"{n / 16:.2f}rem", n), (f"{n * .75:.1f}pt", n),
                         (f"{100 * n / room:.1f}%", n)])

    def box(self, room, depth, floats):
        """A div in a room so wide. floats: may it be a float?"""
        c, style, left, right, pads = self.c, [], 0, 0, 0
        side = c.choice(["left", "right"]) if floats and c.random() < .4 else None
        if side:
            style.append(f"float: {side}")
        most = min(40, room / 8)
        if c.random() < .5:
            if c.random() < .5:
                (a, x), (b, y), (d, z) = (self.length(most, room) for _ in range(3))
                style.append(c.choice([f"margin: {a} {b} {d}", f"margin: {a} {b}", f"margin: {a} {b} {d} {b}"]))
                left = right = y
            else:
                for s in c.sample(["top", "right", "bottom", "left"], 2):
                    a, x = self.length(most, room)
                    style.append(f"margin-{s}: {a}")
                    left, right = (x if s == "left" else left), (x if s == "right" else right)
        if c.random() < .4:
            a, x = self.length(most, room)
            style.append(f"padding: {a}")
            pads = 2 * x
        inner = room - left - right - pads
        bordered = c.random() < .3
        if bordered:
            style.append("box-sizing: border-box")
        if c.random() < (.6 if side else .35) and inner > 100:
            w = c.randrange(80, int(inner) - 4)
            of = w + (pads if bordered else 0)
            style.append(c.choice([f"width: {of}px", f"width: {of}px", f"width: {100 * of / room:.1f}%"]
                                  + ([] if side else [f"max-width: {of}px", f"max-width: {of / 16:.2f}em"])))
            inner = w - 1
            if not side and c.random() < .5:
                style.append(c.choice(["margin-left: auto; margin-right: auto", "margin-left: auto", "margin-inline: auto"]))
        elif side:
            # As wide as what is in it, which must fit wherever that is
            inner = min(inner, 200)
        if c.random() < .15:
            style.append(f"clear: {c.choice(['left', 'right', 'both'])}")
        name = ""
        if not side and c.random() < .15:
            style.append(c.choice(["overflow: hidden", "display: flow-root", "overflow: auto"]))
        elif c.random() < .12:
            name = ' class="fix"'
        c.shuffle(style)
        return f'<div{name} style="{"; ".join(style)}">{self.inside(inner, depth + 1, side)}</div>'

    def inside(self, room, depth, narrow=None):
        c, out = self.c, []
        for _ in range(c.randrange(1, 5 if depth < 3 else 3)):
            kind = c.random()
            if kind < .5 and depth < 5 and room > 60:
                out.append(self.box(room, depth, depth < 4 and not narrow))
            elif kind < .6:
                out.append(self.img(room / 2, f' style="float: {c.choice(["left", "right"])}; margin: {c.randrange(9)}px"') if not narrow
                           else self.img(room, ' style="display: block"'))
            elif kind < .75:
                out.append(self.img(room, ' style="display: block' + c.choice(["", "; margin: 5px auto", "; margin-left: 7px"]) + '"')
                           if room > 30 else self.img(room, ' style="display: block"'))
            elif kind < .8 and not narrow and room > 60:
                h = c.randrange(1, 90)
                out.append(c.choice([
                    f'<div style="height: {h}px; margin: {c.randrange(30)}px 0"></div>',
                    f'<div style="height: {70 + h}px; padding: 5px 0; box-sizing: border-box">{self.img(room, " style=\'display: block\'")}</div>',
                    f'<div style="height: {80 + h}px"><div style="margin: {c.randrange(30)}px 0">{self.img(room, " style=\'display: block\'")}</div></div>']))
            elif narrow:
                out.append(self.img(room, ' style="display: block"'))
            else:
                out.append(f'<div{c.choice(["", "", " align=center", " align=right"])}>{self.words(room)}</div>')
        return "\n".join(out)

    def page(self):
        body = '<img src="x.png" width="50" height="20" alt="" style="display: block">\n' + self.inside(WIDTH - 24, 0)
        return "<style>.fix::after { content: ''; display: block; clear: both }</style>\n" + body


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out, cases = Path(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 200
    pages = [Page(n).page() for n in range(2 * cases)]
    frames = [f"<!DOCTYPE html><html><head>{MORE}</head><body>{p}</body></html>" for p in pages]
    script = """<body><script>const all = %s, out = []; (async () => { for (const text of all) {
      const f = document.createElement('iframe'); f.style = 'width: %dpx; height: 6000px; border: 0'; f.srcdoc = text;
      const loaded = new Promise(r => f.onload = r); document.body.append(f); await loaded;
      const good = [...f.contentDocument.body.querySelectorAll('div, img')].every(e => {
        const p = e.parentElement, r = p.getBoundingClientRect(), s = getComputedStyle(p), m = getComputedStyle(e), b = e.getBoundingClientRect();
        if (p.tagName == 'SPAN') return b.right <= p.parentElement.getBoundingClientRect().right + .1;
        return b.left - parseFloat(m.marginLeft) >= r.left + parseFloat(s.paddingLeft) - .1 &&
          b.right + parseFloat(m.marginRight) <= r.right - parseFloat(s.paddingRight) + .1 });
      out.push(!good ? '' : [...f.contentDocument.querySelectorAll('img')].map(i => { const r = i.getBoundingClientRect();
        return [r.left, r.top, r.width, r.height].map(Math.round).join(' ') }).join('\\n')); f.remove(); }
      document.body.innerHTML = '<pre id=all></pre>'; document.getElementById('all').textContent = JSON.stringify(out); })()</script>""" % (
        json.dumps(frames).replace("</", "<\\/"), WIDTH)
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory, "all.html")
        page.write_text(script)
        result = subprocess.run(["chromium", "--headless", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", "--window-size=1000,800",
                                 "--virtual-time-budget=60000", f"--user-data-dir={directory}/user", "--dump-dom", page.as_uri()],
                                capture_output=True, text=True, timeout=100)
    rects = json.loads(html.unescape(re.search(r'<pre id="all">(.*?)</pre>', result.stdout, re.S)[1]))
    good = [n for n in range(len(pages)) if rects[n]][:cases]
    lines = []
    for g in range(0, len(good), 25):
        name = f"g{g // 25:02}"
        (out / name).write_text("".join(f"%%page {n}\n<!DOCTYPE html><html><body>{pages[n]}</body></html>\n%%rects\n{rects[n]}\n"
                                        for n in good[g:g + 25]) + "%%end\n")
        lines.append(f"/test/tack {WIDTH} /test/files/{name}")
    Path(out.parent, "1.input").write_text("\n".join(lines) + "\nexit\n")
    print(len(good), "pages,", sum(len(rects[n].split("\n")) for n in good), "pictures")


if __name__ == "__main__":
    main()
