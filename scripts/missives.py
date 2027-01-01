#!/usr/bin/env python3
"""Makes the cases of tests/disk/missives: letters, and what `raven show` must say about each.

Run by hand, only to change them. NN is a random letter that Python's `email` package has written: parts in parts, other ways
to write the same, several charsets, attachments. NN.want is what that package reads in it, in the form of `raven show`.
The letters with a name are odd ones, written here by hand; what is shown of those is in tests/disk/missives.expected.
"""
import email
import email.policy
import random
from datetime import datetime, timedelta, timezone
from email.message import EmailMessage
from email.utils import format_datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent / "tests/disk/missives/files"
COUNT = 48
WORDS = ("the raven sat on a stone and said nothing at all while rain fell caf\u00e9 \u00fcber sch\u00f6n \u201cmoss\u201d \u2013 "
         "it\u2019s =20 a=b x_y ? & < > one,two (three) . .. From -- -").split()
SIGNS = str.maketrans({"\u00e9": "e", "\u00fc": "u", "\u00f6": "o", "\u201c": '"', "\u201d": '"', "\u2013": "-", "\u2019": "'"})


def words(rng, low, high):
    return " ".join(rng.choice(WORDS) for _ in range(rng.randint(low, high)))


def fits(text, charset):
    try:
        text.encode(charset)
        return True
    except UnicodeEncodeError:
        return False


def text_for(rng):
    text = "".join(words(rng, 0, 25).strip() + "\n" for _ in range(rng.randint(1, 12)))
    charset = rng.choice([c for c in ("us-ascii", "iso-8859-1", "windows-1252", "utf-8") if fits(text, c)])
    ways = ["quoted-printable", "base64"] + (["7bit"] if charset == "us-ascii" else ["8bit"])
    return text, dict(charset=charset, cte=rng.choice(ways))


def letter(rng):
    m = EmailMessage()
    m["From"] = rng.choice(['"Bell, Ann" <ann@example.org>', "J\u00f6rg Moos <moos@example.org>", "carl@example.org",
                            "\u201cThe Lamp\u201d <lamp@example.org>"])
    m["To"] = "me@example.org"
    zone = timezone(timedelta(minutes=rng.choice([0, 60, 330, -480, -210])))
    m["Date"] = format_datetime(datetime(2026, 1, 1, tzinfo=zone) + timedelta(minutes=rng.randrange(500_000)))
    m["Subject"] = words(rng, 1, 14).strip()
    text, how = text_for(rng)
    m.set_content(text, **how)
    if rng.random() < 0.5:
        m.add_alternative("<html><body><p>This is the <b>other</b> way.</p></body></html>", subtype="html",
                          cte=rng.choice(["quoted-printable", "base64", "7bit"]))
        if rng.random() < 0.4:
            m.get_payload()[1].add_related(rng.randbytes(300), "image", "png", cid="<a@b>", filename="dot.png")
    for _ in range(rng.choice([0, 0, 1, 2, 3])):
        name = rng.choice(["bill.pdf", "caf\u00e9 menu.txt", "a long name with blanks in it.zip", "\u201cquoted\u201d.bin"])
        if rng.random() < 0.3:
            m.add_attachment(text_for(rng)[0], filename=name)
        else:
            m.add_attachment(rng.randbytes(rng.randrange(1, 5000)), "application", "octet-stream", filename=name)
    return m.as_bytes(policy=email.policy.SMTP if rng.random() < 0.7 else email.policy.default)


def want(data):
    m = email.message_from_bytes(data, policy=email.policy.default)
    when = m["Date"].datetime.astimezone(timezone.utc)
    lines = [f"From: {m['From']}", f"To: {m['To']}",
             f"Date: {when:%a} {when.day} {when:%b %Y, %H:%M}", f"About: {m['Subject']}"]
    body = m.get_body(("plain",))
    for part in m.walk():
        if part.is_multipart() or part is body or part.get_content_type() == "text/html":
            continue
        lines.append(f"Attached: {part.get_filename()}, {len(part.get_payload(decode=True))} bytes")
    text = body.get_payload(decode=True).decode(body.get_content_charset()).replace("\r", "").rstrip(" \n")
    return ("\n".join(lines) + "\n\n" + text + "\n").translate(SIGNS).encode("ascii")


def crlf(text):
    return text.lstrip("\n").replace("\n", "\r\n").encode("latin-1")


ODD = {
    "html": crlf("""
From: =?utf-8?B?TGFtcCAmIENv?= <news@example.org>
Date: Thu, 31 Dec 2026 23:30:00 +0100
Subject: Only HTML =?iso-8859-1?q?with_caf=E9?=
 =?UTF-8?Q?_and?= =?UTF-8?Q?_more?=
MIME-Version: 1.0
Content-Type: text/html; charset="UTF-8"
Content-Transfer-Encoding: quoted-printable

<html><head><title>Not seen</title><style>p { color: red }</style></head>
<body><!-- a <b>comment</b> -->
<h1>Lamps &amp; oil</h1><p>Dear reader,<br>this is &ldquo;new&rdquo;:
 <a href=3D"https://lamp.example/a?x=3D1&amp;y=3D2">read more</a>, or
<a href=3D'https://lamp.example/a?x=3D1&amp;y=3D2'>again</a>, or <a href=3D"http://lamp.example/">http://lamp.example</a>.</p>
<script>alert("<p>no</p>")</script>
<ul><li>one<li>two &lt;tags&gt;</ul>
<table><tr><td>1</td><td>2</td></tr><tr><td>3</td><td>4</td></tr></table>
<div><div><div>deep</div></div></div><br><br><br>
<img src=3D"http://spy.example/dot.gif" width=3D1 height=3D1><img src=3D"x.png" alt=3D"a drawn lamp">
<a href=3D"mailto:me@example.org">write</a> <a href=3D"javascript:alert(1)">run</a> 1 < 2
=C3=BC=E2=80=94end&zwnj;&nbsp;&#8199;.</body></html>
"""),
    "flowed": crlf("""
from: Ann <ann@example.org>
SUBJECT:   A letter
\twhose head goes on
date: 1 Feb 27 08:05 EST
content-type: TEXT/PLAIN; Format=Flowed

This line goes \non here, and \nends.
A tab\there.
-- \nAnn
"""),
    "bare": b"No head at all, just a line.\nAnd another.\n",
    "empty": b"",
    "headless": b"\r\nOnly a body.\r\n",
    "cut": crlf("""
From: cut@example.org
Subject: =?utf-8?B?Y3V0
Content-Type: multipart/mixed; boundary="=_x(1)"

What nobody sees.
--=_x(1)
Content-Type: text/plain; charset=utf-8

First part.
--=_x(1)
Content-Type: application/pdf; name*=UTF-8''caf%C3%A9%20%2F..%2Fx.pdf
Content-Transfer-Encoding: base64

SGVsbG8gdGhlcmUs"""),
    "nested": crlf("""
From: "A \\"quoted\\" name" <q@example.org>
Subject: Sent on
Content-Type: multipart/mixed; boundary=aa

--aa
Content-Type: multipart/alternative; boundary=aab

--aab
Content-Type: text/plain

  \n
--aab
Content-Type: text/html

<p>The plain way is empty, so this counts.
--aab--

--aa
Content-Type: message/rfc822

From: inner@example.org
Subject: Inside

A letter in a letter.
--aa
Content-Type: text/plain
Content-Disposition: inline

And a last word.
--aa--
After the end.
"""),
    "foreign": b"From: x@example.org\r\nSubject: \xe9t\xe9 raw\r\nContent-Type: text/plain; charset=koi8-r\r\n\r\nplain and \xf0\xd2 not\r\n",
    "loops": b"Subject: deep\r\n" + b"".join(
        b"Content-Type: multipart/mixed; boundary=b%d\r\n\r\n--b%d\r\n" % (i, i) for i in range(30)) + b"\r\nat the bottom\r\n",
    "strange": b"Subject: =?utf-8?Q?=\r\nContent-Type: multipart/mixed; boundary=\r\n\r\n--\r\n\r\n=?=?=?\r\n",
    "equals": b"Content-Transfer-Encoding: quoted-printable\r\n\r\na=\r\nb=3Dc = d=zz=4\r\ne=",
}

if __name__ == "__main__":
    HERE.mkdir(parents=True, exist_ok=True)
    for old in HERE.iterdir():
        old.unlink()
    rng = random.Random(1231)
    names = []
    for i in range(COUNT):
        data = letter(rng)
        names.append(f"{i:02}")
        (HERE / names[-1]).write_bytes(data)
        (HERE / f"{names[-1]}.want").write_bytes(want(data))
    for name, data in ODD.items():
        (HERE / name).write_bytes(data)
    lines = [f"raven show /test/files/{n} >it; cmp it /test/files/{n}.want && echo {n} is right" for n in names]
    lines += [f"raven show /test/files/{n}" for n in ODD]
    lines += ["raven show /test/files/none", "raven", "exit"]
    (HERE.parent / "1.input").write_text("\n".join(lines) + "\n")
    print(f"{len(names)} random letters, {len(ODD)} odd ones")
