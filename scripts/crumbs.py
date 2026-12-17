#!/usr/bin/env python3
"""Makes the cases of tests/disk/crumbs: which cookies Chromium sends back, on made-up visits to made-up
sites, which are all this computer itself. Run it by hand, only to add some; it needs chromium and openssl.

Usage: crumbs.py > tests/disk/crumbs/files/visits

Each line is a visit: SCHEME HOST PATH METHOD, what was sent as Cookie (- for nothing), and what the
server sets, each of them after a tab. Every visit comes from the page before it, by a script there."""
import http.server
import random
import ssl
import subprocess
import sys
import tempfile
import threading

FAR, PAST = "Fri, 01 Jan 2038 00:00:00 GMT", "Sat, 01 Jan 2000 00:00:00 GMT"
# @ is the whole host, % the part of it that belongs to one owner, = the host without its first name
SET = ["a=1", "a=2", "b=3", "  c = 4 5 ", "d=x=y=z", "e=", "f=\"6\"", "a=7; Path=/", "a=8; Path=/in", "b=9; path=/in/",
       "g=1; Domain=%", "g=2; Domain=.%", "g=3; domain=@", "h=4; Domain==", "h=5; Domain=other.com", "h=6; Domain=com",
       "h=7; Domain=co.uk", "h=8; Domain=x.@", "h=9; Domain=", "i=1; Secure", "i=2; Path=/; Secure", "i=3; Path=/",
       "j=1; HttpOnly", "j=2; Max-Age=0", "j=3; Max-Age=1000", "j=4; Max-Age=-5", "j=5; max-age=x", "a=; Max-Age=0",
       f"k=1; Expires={FAR}", f"k=2; Expires={PAST}", "k=3; Expires=Friday, 01-Jan-38 00:00:00 GMT",
       "k=4; Expires=Sat Jan  1 00:00:00 2000", "k=5; Expires=nonsense", "k=6; Expires=1 Jan 2000 24:00:00",
       "k=7; Expires=31 Feb 2000 10:00:00", "k=8; Expires=01 Jan 00 1:2:3", f"k=9; Expires={PAST}; Max-Age=100",
       f"k=0; Max-Age=0; Expires={FAR}", "l=1; SameSite=Strict", "l=2; SameSite=Lax", "l=3; SameSite=None",
       "l=4; SameSite=None; Secure", "l=5; SameSite=what", "__Secure-m=1", "__Secure-m=2; Secure", "__Host-n=1; Secure; Path=/",
       "__Host-n=2; Secure; Path=/in", "__Host-n=3; Secure; Path=/; Domain=%", "__host-n=4; Path=/", "o=1; Path=in", "o=2; Path=",
       "o=3; Path=/i", "o=4; Path=/in/deep", "p=1;;; Path=/ ;", "p=2; Path=/; Path=/in", "P=3; PATH=/", "q=1; Secure=no",
       "r=é; Path=/", "s=1,t=2; Path=/"]
HOSTS = ["%", "www.%", "a.www.%", "shop.%"]
PATHS = ["/", "/in", "/in/", "/in/page", "/inside", "/in/deep/page?q=/x", "/other"]


SAME = [one + "; Path=/" * (number % 2) for number, one in enumerate(one for one in SET if "SameSite" in one and "what" not in one)]


def visits(number):
    choose = random.Random(number)
    owner = choose.choice([f"case{number}.com", f"case{number}.org", f"c{number}.co.uk", f"case{number}.de"])
    if number == 7:
        owner = "127.0.0.1"
    common = choose.sample(SET, 9)
    if number % 5 == 0:
        common = SAME
    for _ in range(choose.randrange(4, 9)):
        host = owner if owner[0] == "1" else choose.choice(HOSTS).replace("%", owner)
        sets = [choose.choice(common) for _ in range(choose.randrange(0, 4))]
        method = "POST" if choose.random() < .2 else "GET"
        yield [choose.choice(["http", "https", "https"]), host, choose.choice(PATHS), method,
               [s.replace("%", owner).replace("Domain==", "Domain=" + host.split(".", 1)[1]).replace("@", host) for s in sets], number % 5]


steps = [visit for number in range(int(sys.argv[1]) if len(sys.argv) > 1 else 150) for visit in visits(number)]
for before, visit in zip(steps, steps[1:]):
    # Chromium asks before it sends something from https to http. For two minutes it also sends new cookies that don't
    # say SameSite with a form of another site, or from http to https. InvisOS never does.
    if before[0] != visit[0] and (before[0] == "https" or visit[5]) or visit[5] and visit[1].split(".")[-2:] != before[1].split(".")[-2:]:
        visit[3] = "GET"
sent, ports, done = [], {}, threading.Event()


class Answer(http.server.BaseHTTPRequestHandler):
    def answer(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        at = len(sent)
        if at == len(steps) or self.path != steps[at][2] or self.headers["Host"].split(":")[0] != steps[at][1]:
            self.send_error(404)
            return
        sent.append(self.headers.get("Cookie", "-"))
        self.send_response(200)
        for one in steps[at][4]:
            self.send_header("Set-Cookie", one.encode().decode("latin-1"))
        self.send_header("Content-Type", "text/html")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if at + 1 == len(steps):
            done.set()
            return
        scheme, host, path, method = steps[at + 1][:4]
        self.wfile.write(f"""<form method={method} action="{scheme}://{host}:{ports[scheme]}{path}"></form><script>
if ("{method}" == "GET") location = document.forms[0].getAttribute("action"); else document.forms[0].submit()</script>""".encode())

    do_GET = do_POST = answer

    def log_message(self, *_):
        pass


class Server(http.server.ThreadingHTTPServer):
    def handle_error(self, *_):
        pass  # connections that Chromium opened and didn't need


with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as directory:
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=test", "-days", "2", "-keyout",
                    f"{directory}/key", "-out", f"{directory}/cert"], check=True, capture_output=True)
    for scheme in "http", "https":
        server = Server(("127.0.0.1", 0), Answer)
        if scheme == "https":
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(f"{directory}/cert", f"{directory}/key")
            server.socket = context.wrap_socket(server.socket, server_side=True)
        ports[scheme] = server.server_port
        threading.Thread(target=server.serve_forever, daemon=True).start()
    scheme, host, path = steps[0][:3]
    steps[0][3] = "GET"
    browser = subprocess.Popen(["chromium", "--headless", "--no-sandbox", "--disable-gpu", "--ignore-certificate-errors",
                                "--disable-features=HttpsUpgrades,HttpsFirstBalancedModeAutoEnable", "--remote-debugging-port=0",
                                "--host-resolver-rules=MAP * 127.0.0.1", f"--user-data-dir={directory}/user",
                                f"{scheme}://{host}:{ports[scheme]}{path}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    finished = done.wait(300)
    browser.terminate()
    browser.wait()
if not finished:
    sys.exit(f"crumbs.py: it stopped at visit {len(sent)} of {len(steps)}: {steps[len(sent)]}")
for (scheme, host, path, method, sets, _), cookies in zip(steps, sent):
    print("\t".join([f"{scheme} {host} {path} {method}", cookies.encode("latin-1").decode()] + sets))
