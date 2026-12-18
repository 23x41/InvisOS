#!/usr/bin/env python3
"""Makes the cases of tests/disk/palls: made-up pages with style sheets, and what Chromium computes for each element in
their bodies, in the form that the test program drape writes. Run it by hand, only to change them; it needs chromium
and Pillow, for the names of colours.

Usage: palls.py DIRECTORY [CASES]

DIRECTORY gets cNNN.html, gNN.looks for each ten cases, and 1.input. Only what InvisOS means to do as Chromium does is made:
no :not() and the like, which InvisOS never matches, no monospace, whose size Chromium changes, and no inherit for
properties that aren't inherited."""
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import ImageColor

NAMES = sorted(ImageColor.colormap)
TAGS = ["div", "p", "span", "section", "b", "i", "em", "strong", "u", "s", "small", "h2", "center", "ul", "font", "table"]
CLASSES = ["a", "b", "c", "note", "Big", "x-y"]
IDS = ["one", "two", "three", "Four"]
ATTRIBUTES = ["name", "type"]
WORDS = ["ghost", "fog", "veil hall", "x", "lamp-room", "Dark"]

# Chromium's own script, which writes what it computed instead of the page
COMPUTE = """<script>
addEventListener('DOMContentLoaded', () => {
  const hex = (r, g, b, a) => [r, g, b].map(v => (+v).toString(16).padStart(2, '0')).join('') +
    (a === undefined || +a === 1 ? '' : Math.round(+a * 255).toString(16).padStart(2, '0'));
  const colour = c => { const m = c.match(/[\\d.]+/g); return hex(m[0], m[1], m[2], m[3]); };
  const lines = [];
  const walk = (e, depth) => {
    for (const k of e.children) {
      const s = getComputedStyle(k), d = s.display, t = s.textDecorationLine, w = s.whiteSpace;
      const back = colour(s.backgroundColor);
      const align = {center: 'center', '-webkit-center': 'center', right: 'right', end: 'right', '-webkit-right': 'right'};
      lines.push('  '.repeat(depth) + k.tagName.toLowerCase() + (k.id ? '#' + k.id : '') + ' ' +
        (d === 'none' ? 'none' : /^(inline|contents|ruby)/.test(d) ? 'inline' : 'block') + ' ' + colour(s.color) + ' ' +
        (/00$/.test(back) && back.length === 8 ? '-' : back) + ' ' + (+s.fontWeight >= 600 ? 'bold' : 'normal') + ' ' +
        (/^(italic|oblique)/.test(s.fontStyle) ? 'italic' : 'upright') + ' ' +
        (t.includes('underline') ? (t.includes('line-through') ? 'both' : 'under') : t.includes('line-through') ? 'through' : 'none') +
        ' ' + (align[s.textAlign] || 'left') + ' ' + Math.round(parseFloat(s.fontSize)) + ' ' +
        (/mono|courier|consolas/i.test(s.fontFamily) ? 'mono' : 'other') + ' ' + (s.listStyleType === 'none' ? 'none' : 'some') +
        ' ' + (['pre', 'pre-wrap', 'break-spaces'].includes(w) ? 'pre' : 'normal'));
      walk(k, depth + 1);
    }
  };
  walk(document.body, 1);
  document.body.innerHTML = '<pre id=computed></pre>';
  document.getElementById('computed').textContent = lines.join('\\n');
});
</script>"""


class Case:
    def __init__(self, number):
        self.choose = random.Random(number)
        self.variables = []

    def pick(self, things):
        return self.choose.choice(things)

    def chance(self, p):
        return self.choose.random() < p

    def colour(self, ink):
        c, n = self.choose, self.choose.randrange
        kinds = [
            lambda: "#" + "".join(c.choice("0123456789abcdefABCDEF") for _ in range(c.choice([3, 4, 6, 8]))),
            lambda: f"rgb({n(256)}, {n(256)}, {n(256)})",
            lambda: f"rgb({n(256)} {n(256)} {n(256)})",
            lambda: f"rgba({n(256)}, {n(256)}, {n(256)}, {c.choice(['0', '0.5', '.25', '1', '0.8'])})",
            lambda: f"rgb({n(256)} {n(256)} {n(256)} / {c.choice(['50%', '0.3', '1'])})",
            lambda: f"rgb({n(101)}%, {n(101)}%, {n(101)}%)",
            lambda: f"hsl({n(360)}, {n(101)}%, {n(101)}%)",
            lambda: f"hsl({n(360)}deg {n(101)}% {n(101)}%)",
            lambda: f"hsla({n(720) - 360}, {n(101)}%, {n(101)}%, 0.{n(10)})",
            lambda: f"hsl({c.choice(['0.5turn', '120deg', '1rad', '200grad'])} {n(101)}% {n(101)}%)",
            lambda: c.choice(NAMES),
            lambda: c.choice(NAMES).upper(),
            lambda: "transparent",
            lambda: c.choice(["inherit", "initial", "unset", "revert"]) if ink else "transparent",
            lambda: "currentcolor" if ink else "red",
            lambda: f"var(--{c.choice('pqr')}, {c.choice(NAMES)})",
        ]
        return c.choice(kinds if ink is not None else kinds[:13])()

    def size(self):
        c, n = self.choose, self.choose.randrange
        return c.choice([f"{n(8, 40)}px", f"{n(6, 30)}pt", f"{c.choice(['1', '1.5', '0.8', '.75', '2', '1.25'])}em",
                         f"{c.choice(['1', '1.5', '0.875', '2'])}rem", f"{c.choice([50, 80, 100, 120, 150, 200])}%",
                         c.choice(["xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large"]),
                         c.choice(["smaller", "larger"]), c.choice(["inherit", "initial", "unset"])])

    def declaration(self):
        c = self.choose
        name, value = c.choice([
            lambda: ("color", self.colour(True)),
            lambda: ("background-color", self.colour(False)),
            lambda: ("background", c.choice([self.colour(False), f"url(x.png) no-repeat {self.colour(False)}", "none",
                                             "url(y.png)", f"{self.colour(False)} url(z.png) top left"])),
            lambda: ("display", c.choice(["none", "block", "inline", "inline-block", "flex", "grid", "list-item",
                                          "table", "contents", "inline-flex", "flow-root", "initial", "unset"])),
            lambda: ("font-weight", c.choice(["bold", "normal", "bolder", "400", "500", "600", "700", "800", "inherit"])),
            lambda: ("font-style", c.choice(["italic", "oblique", "normal", "oblique 10deg", "inherit", "initial"])),
            lambda: ("text-decoration", c.choice(["none", "underline", "line-through", "underline line-through",
                                                  "overline", "underline dotted red", "line-through wavy",
                                                  f"{self.colour(False)} underline"])),
            lambda: ("text-decoration-line", c.choice(["none", "underline", "line-through", "overline underline"])),
            lambda: ("text-align", c.choice(["left", "right", "center", "justify", "start", "end", "inherit", "initial"])),
            lambda: ("font-size", self.size()),
            lambda: ("font-family", c.choice(['"Courier New", serif', "Georgia, serif", "sans-serif", "Consolas",
                                              "'DejaVu Sans Mono'", "inherit", "Arial"])),
            lambda: ("font", c.choice([f"bold {self.size()} Georgia", f"italic 600 {self.size()}/1.5 'Courier New'",
                                       f"{self.size()} serif", f"italic small-caps bold 14px/2 Arial, sans-serif",
                                       "12px", "bold"])),
            lambda: ("list-style", c.choice(["none", "square inside", "disc", "none outside"])),
            lambda: ("list-style-type", c.choice(["none", "circle", "decimal", "inherit"])),
            lambda: ("white-space", c.choice(["pre", "pre-wrap", "normal", "nowrap", "pre-line", "break-spaces",
                                              "inherit"])),
            lambda: ("colour", "red"),
            lambda: ("margin", "0 auto"),
            lambda: ("color", "red background: blue"),
        ])()
        important = " !important" if c.random() < .1 else ""
        return f"{c.choice(['', ' ', '  '])}{name}{c.choice([':', ': ', ' :'])}{value}{important}"

    def compound(self):
        c = self.choose
        parts = []
        if c.random() < .6:
            parts.append(c.choice(TAGS + ["li", "td", "tr", "*"]))
        for _ in range(c.choice([0, 1, 1, 2])):
            parts.append(c.choice([
                lambda: "." + c.choice(CLASSES), lambda: "#" + c.choice(IDS),
                lambda: f"[{c.choice(ATTRIBUTES)}]",
                lambda: f"[{c.choice(ATTRIBUTES)}{c.choice(['=', '~=', '^=', '$=', '*=', '|='])}"
                        f"{c.choice(['ghost', '\"veil\"', 'fog', 'Dark', 'lamp', 'x'])}{c.choice(['', '', ' i'])}]",
                lambda: c.choice([":first-child", ":last-child", ":only-child", ":hover", "::before", ":link", ":focus"]),
            ])())
        return "".join(parts) or "*"

    def selector(self):
        c = self.choose
        s = self.compound()
        for _ in range(c.choice([0, 0, 1, 1, 2])):
            s = self.compound() + c.choice([" ", " > ", ">", " + ", " ~ "]) + s
        return s

    def rule(self):
        c = self.choose
        selectors = ", ".join(self.selector() for _ in range(c.choice([1, 1, 1, 2, 3])))
        declarations = ";".join(self.declaration() for _ in range(c.choice([1, 2, 3, 4])))
        return f"{selectors} {{{declarations}{c.choice([';', '', '; '])}}}"

    def sheet(self):
        c = self.choose
        out = []
        if c.random() < .5:
            out.append(":root { " + "; ".join(f"--{v}: {self.colour(None)}" for v in "pq") + " }")
        for _ in range(c.randrange(4, 16)):
            if c.random() < .12:
                query = c.choice(["(min-width: 500px)", "(max-width: 500px)", "print", "not print", "screen",
                                  "(orientation: landscape)", "(min-width: 1000px)", "(prefers-color-scheme: dark)",
                                  "screen and (max-width: 1200px)", "(width >= 600px)", "all and (min-width:40em)"])
                out.append(f"@media {query} {{ {self.rule()} {self.rule()} }}")
            elif c.random() < .05:
                out.append(c.choice(["/* comment { color: red } */", "@import url(x.css);", "@font-face { font-family: x }",
                                     "@supports (display: grid) { div { color: red } }",
                                     "@supports not (display: grid) { p { color: blue } }", "; p { color: green }", "garbage { ;", "}"]))
            else:
                out.append(self.rule())
        return "\n".join(out)

    def element(self, depth):
        c = self.choose
        tag = c.choice(TAGS) if depth < 5 else c.choice(["span", "b", "i"])
        about = ""
        if c.random() < .5:
            about += f' class="{" ".join(c.sample(CLASSES, c.choice([1, 1, 2])))}"'
        if c.random() < .25:
            about += f' id="{c.choice(IDS)}"'
        if c.random() < .2:
            about += f' {c.choice(ATTRIBUTES)}="{c.choice(WORDS)}"'
        if c.random() < .15:
            about += f' style="{";".join(self.declaration() for _ in range(c.choice([1, 2]))).replace(chr(34), chr(39))}"'
        if c.random() < .05:
            about += " hidden"
        if tag == "font" and c.random() < .7:
            about += f' color="{c.choice(["red", "#f00", "ff6600", "chucknorris", "#12345", "  blue ", "#abcdefabc"])}"'
        if tag == "ul":
            inside = "".join(f"<li{about if c.random() < .3 else ''}>{self.inside(depth + 1)}</li>" for _ in range(c.randrange(1, 4)))
        elif tag == "table":
            cell = lambda: f"<td{' bgcolor=' + c.choice(['#ff6600', 'silver', 'f6f6ef']) if c.random() < .4 else ''}>" \
                           f"{self.inside(depth + 1)}</td>"
            inside = "".join(f"<tr>{''.join(cell() for _ in range(c.randrange(1, 3)))}</tr>" for _ in range(c.randrange(1, 3)))
        else:
            inside = self.inside(depth + 1)
        return f"<{tag}{about}>{inside}</{tag}>"

    def inside(self, depth):
        c = self.choose
        if depth > 5:
            return c.choice(WORDS)
        return " ".join(self.element(depth) if c.random() < .7 else c.choice(WORDS) for _ in range(c.randrange(1, 4)))

    def page(self):
        c = self.choose
        head = f"<style>\n{self.sheet()}\n</style>"
        if c.random() < .2:
            head += f"<style media=\"{c.choice(['print', 'screen', '(max-width: 500px)', 'all'])}\">{self.rule()}</style>"
        body = self.inside(1)
        if c.random() < .3:
            body += f"<style>{self.rule()}</style>"
        return head, body


def computed(directory, number, head, body):
    page = Path(directory, f"{number}.html")
    page.write_text(f"<!DOCTYPE html><html><head><meta charset=utf-8>{head}{COMPUTE}</head><body>{body}</body></html>")
    result = subprocess.run(["chromium", "--headless", "--no-sandbox", "--disable-gpu", "--window-size=860,600",
                             "--blink-settings=preferredColorScheme=1",
                             f"--user-data-dir={directory}/user", "--dump-dom", page.as_uri()],
                            capture_output=True, text=True, timeout=60)
    text = result.stdout.split('<pre id="computed">', 1)[1].split("</pre>", 1)[0]
    text = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", '"')
    return text + "\n" if text else ""


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out, cases = Path(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 120
    inputs = []
    with tempfile.TemporaryDirectory() as directory:
        for group in range(0, cases, 10):
            looks, names = [], []
            for number in range(group, min(group + 10, cases)):
                head, body = Case(number).page()
                name = f"c{number:03}.html"
                (out / name).write_text(f"<!DOCTYPE html><html><head><meta charset=utf-8>{head}</head><body>{body}</body></html>\n")
                looks.append(f"/test/files/{name}\n" + computed(directory, number, head, body))
                names.append(f"/test/files/{name}")
            (out / f"g{group // 10:02}.looks").write_text("".join(looks))
            inputs.append(f"/test/drape {' '.join(names)} > /tmp/looks\ncmp /tmp/looks /test/files/g{group // 10:02}.looks\n")
    Path(out.parent, "1.input").write_text("".join(inputs))


if __name__ == "__main__":
    main()
