#!/usr/bin/env python3
"""What InvisOS should make of web pages, according to others: html5lib for the tree, Python's unicodedata for signs.

  scripts/pages.py tree FILE.html        the tree of a page, as the test program `skeleton` shows it
  scripts/pages.py signs                 the lines of signs.veil with the substitutes and the names of signs
  scripts/pages.py all DIRECTORY         makes NAME.tree for every NAME.html there, and the list of all signs, signs.txt

Run by hand; it needs html5lib. The disk test `skeletons` compares with what it made.
"""
import codecs
import html.entities
import sys
import unicodedata
import warnings
from pathlib import Path

# The attributes that bones.veil keeps, in its order
KEPT = ("href src alt name value type action method id colspan rowspan checked selected hidden width height align "
        "bgcolor color size content disabled start placeholder maxlength label open charset http-equiv multiple valign "
        "enctype readonly class style rel media").split()
BOX, HARD_SPACE = "\x7f", "\xa0"

GREEK = dict(zip("αβγδεζηθικλμνξοπρςστυφχψω",
                 "a b g d e z e th i k l m n x o p r s s t y ph ch ps o".split()))
CYRILLIC = dict(zip("абвгдежзийклмнопрстуфхцчшщъыьэюяђѓєѕіїјљњћќўџґ",
                    "a b v g d e zh z i i k l m n o p r s t u f kh ts ch sh shch ' y ' e yu ya dj g ye dz i yi j lj nj c k u dz g".split()))
OTHERS = {
    "ß": "ss", "ẞ": "SS", "Æ": "AE", "æ": "ae", "Œ": "OE", "œ": "oe", "Ø": "O", "ø": "o", "Đ": "D", "đ": "d", "Ð": "D", "ð": "d",
    "Þ": "Th", "þ": "th", "Ł": "L", "ł": "l", "ı": "i", "Ħ": "H", "ħ": "h", "Ŋ": "Ng", "ŋ": "ng", "Ŧ": "T", "ŧ": "t", "ĸ": "k",
    "ə": "e", "ʻ": "'", "ʼ": "'", "ʹ": "'", "ʺ": '"', "ˈ": "'", "ˌ": ",", "ː": ":", "ˆ": "^",
    "¡": "!", "¢": "c", "£": "GBP", "¤": "$", "¥": "JPY", "¦": "|", "§": "S.", "©": "(c)", "«": "<<", "¬": "!", "®": "(R)",
    "°": "o", "±": "+-", "´": "'", "µ": "u", "¶": "P.", "·": ".", "»": ">>", "¿": "?", "×": "x", "÷": "/", "¨": '"', "¯": "-", "¸": ",",
    "‐": "-", "‑": "-", "‒": "-", "–": "-", "—": "--", "―": "--", "‖": "||", "‘": "'", "’": "'", "‚": ",", "‛": "'", "“": '"', "”": '"',
    "„": '"', "‟": '"', "†": "+", "‡": "++", "•": "*", "‣": ">", "‧": ".", "‰": "o/oo", "′": "'", "″": '"', "‵": "'", "‹": "<", "›": ">",
    "⁄": "/", "€": "EUR", "₤": "GBP", "₩": "KRW", "₪": "ILS", "₫": "VND", "₹": "INR", "₽": "RUB", "₿": "BTC", "№": "No", "™": "(TM)",
    "←": "<-", "↑": "^", "→": "->", "↓": "v", "↔": "<->", "↗": "->", "↵": "<-", "⇐": "<=", "⇒": "=>", "⇔": "<=>",
    "−": "-", "∗": "*", "∙": ".", "√": "sqrt", "∞": "inf", "∼": "~~", "≈": "~~=", "≠": "!=", "≡": "==", "≤": "<=", "≥": ">=", "≪": "<<", "≫": ">>",
    "∈": "in", "∑": "sum", "∏": "prod", "∫": "int", "∂": "d", "∅": "0", "∧": "and", "∨": "or", "∪": "u", "∩": "n", "⋅": ".", "∣": "|", "∥": "||",
    "─": "-", "│": "|", "┌": "+", "┐": "+", "└": "+", "┘": "+", "├": "+", "┤": "+", "┬": "+", "┴": "+", "┼": "+", "═": "=", "║": "|",
    "■": "#", "□": "[]", "▪": "*", "▫": "*", "▲": "^", "△": "^", "▴": "^", "▶": ">", "▸": ">", "►": ">", "▼": "v", "▽": "v", "▾": "v",
    "◀": "<", "◂": "<", "◄": "<", "○": "o", "●": "*", "◦": "o", "★": "*", "☆": "*", "♥": "<3", "♠": "spades", "♣": "clubs", "♦": "diamonds",
    "✓": "v", "✔": "v", "✕": "x", "✖": "x", "✗": "x", "✘": "x", "❤": "<3", "⟨": "<", "⟩": ">", "〈": "<", "〉": ">", "　": HARD_SPACE}
LAST = 0x2800  # after this only a few have a substitute
FEW = [range(0xfb00, 0xfb05), range(0xff01, 0xff5f), range(0x1d400, 0x1d6a4), range(0x1d7ce, 0x1d800)]
CP1252 = {i: ord(bytes([i]).decode("cp1252", "replace").replace("\ufffd", chr(i))) for i in range(128, 160)}


def substitute(code):
    """What we write for a sign: nothing, one or more of our letters, or the hollow box."""
    c = chr(code)
    if code < 127:
        return c if code > 31 or c in "\n\t" else ""
    if c in OTHERS:
        return OTHERS[c].replace("~~", "~")
    kind = unicodedata.category(c)
    if code >= LAST and kind not in ("Cf", "Mn") and not any(code in r for r in FEW):
        return BOX
    if c == HARD_SPACE or code in (0x2007, 0x202f):
        return HARD_SPACE
    if kind == "Zs":
        return " "
    if kind in ("Cc", "Cf", "Mn", "Me", "Zl", "Zp"):
        return ""
    plain = "".join(p for p in unicodedata.normalize("NFKD", c) if not unicodedata.combining(p))
    for table in (GREEK, CYRILLIC):
        for given in (c, plain):
            if len(given) == 1 and given.lower() in table:
                new = table[given.lower()]
                return new if given == given.lower() else new.capitalize()
    plain = "".join(OTHERS.get(p, p).replace("~~", "~") for p in plain)
    return plain if plain and plain.isascii() and plain.isprintable() and len(plain) < 7 else BOX


def lines(name, words, size=118):
    line = ""
    for word in words:
        if len(line) + len(word) > size:
            yield f'    {name} "{line}"'
            line = ""
        line += word.replace("\\", "\\\\").replace('"', '\\"').replace(BOX, "\\x7f") + " "
    yield f'    {name} "{line}"'


def signs():
    words, before = [], None
    for code in [*range(0xa0, LAST)]:
        new = substitute(code)
        if new == BOX or unicodedata.category(chr(code)) == "Cn":
            continue
        if before != code - 1:
            words.append(f"={code:x}")
        before = code
        words.append({"": "~", "~": "~~", " ": "_", HARD_SPACE: "^^"}.get(new, new))
    yield from lines("signs_are", words)
    first = ["amp", "lt", "gt", "quot", "nbsp", "apos"]
    names = dict(html.entities.name2codepoint) | {"apos": 39, "AMP": 38, "LT": 60, "GT": 62, "QUOT": 34, "COPY": 169, "REG": 174}
    for extra in ("NewLine Tab excl num dollar percnt lpar rpar ast plus comma period sol colon semi equals quest commat lsqb "
                  "lbrack bsol rsqb rbrack lowbar grave lcub lbrace verbar vert rcub rbrace check star starf phone hyphen dash "
                  "ZeroWidthSpace horbar caron breve inodot lstrok Lstrok scaron zcaron Zcaron ccaron Ccaron cacute nacute").split():
        names[extra] = ord(html.entities.html5[extra + ";"])
    yield from lines("names_are", [w for n in first + sorted(set(names) - set(first)) for w in (n, f"{names[n]:x}")])


def shown(text):
    out = ""
    for byte in text.encode("latin-1") if text.isascii() or all(ord(c) < 256 for c in text) else text.encode():
        c = chr(byte)
        out += {"\n": "\\n", "\t": "\\t", '"': '\\"', "\\": "\\\\"}.get(c, c if 32 <= byte < 127 else f"\\x{byte:02x}")
    return out


def as_windows(error):
    """Bytes that aren't UTF-8 are those of windows-1252."""
    return "".join(chr(CP1252.get(b, b)) for b in error.object[error.start:error.end]), error.end


def tree(data):
    import html5lib
    codecs.register_error("windows", as_windows)
    warnings.simplefilter("ignore")
    page = html5lib.parse(data.decode("utf-8", "windows"), treebuilder="dom", namespaceHTMLElements=False)
    out = []

    def walk(node, depth):
        text = ""

        def flush():
            nonlocal text
            text = "".join(substitute(ord(c)) for c in text)
            # White space between the parts of a page is of no use to anybody.
            if text.strip(" \t\n\r\f") or text and depth > 1 and node.tagName.lower() not in ("html", "head"):
                out.append("  " * depth + f'"{shown(text)}"')
            text = ""
        for child in node.childNodes:
            if child.nodeType == child.TEXT_NODE:
                text += child.data
            elif child.nodeType == child.ELEMENT_NODE:
                name = child.tagName.lower()
                flush()
                about = {k.lower(): v for k, v in child.attributes.items()}
                says = "".join(f' {k}="{shown(about[k].encode().decode("latin-1"))}"' for k in KEPT if k in about)
                out.append("  " * depth + name + says)
                if name not in ("script", "style", "template", "noframes", "iframe", "noembed"):
                    walk(child, depth + 1)
        flush()
    walk(page, 0)
    return "\n".join(out) + "\n"


def main():
    if sys.argv[1:] == ["signs"]:
        print("\n".join(signs()))
    elif sys.argv[1:2] == ["tree"]:
        sys.stdout.write(tree(Path(sys.argv[2]).read_bytes()))
    elif sys.argv[1:2] == ["all"]:
        for path in sorted(Path(sys.argv[2]).glob("*.html")):
            path.with_suffix(".tree").write_text(tree(path.read_bytes()))
        Path(sys.argv[2], "signs.txt").write_text("".join(
            f"{code:x} {shown(substitute(code))}\n" for part in [range(32, LAST), *FEW] for code in part
            if unicodedata.category(chr(code)) != "Cn" and substitute(code) != BOX))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
