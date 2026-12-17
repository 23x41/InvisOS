# HTTPS

> **Approved 2026-12-17** with the recommended decisions (Q33). This is part 3 of Q31. All five steps are built: `get` takes `https` addresses.

The aim: `get https://en.wikipedia.org/` works, and stops with a clear message if the server can't prove who it is.

## What was measured for this plan

**What web sites need.** 25 well-known sites were asked from Linux with OpenSSL. Every one of them accepted TLS 1.3 with the cipher
ChaCha20-Poly1305 and the key exchange X25519 alone. In the 11 chains that were looked at, the signatures were ECDSA on P-256 and P-384,
and RSA with 2048 and 4096 bits. Sites that only have TLS 1.2 won't work.

**How fast Veil is.** A test program in Veil, on the Linux VM:

| Step | Measured |
| --- | --- |
| Multiply two numbers modulo a third, 256 bits | 12 µs |
| The same with 384 bits | 23 µs |
| With 2048 bits | 0.54 ms |
| With 4096 bits | 2.1 ms |
| ChaCha20, 64 bytes | 42 µs |
| SHA-512, 128 bytes (`password.veil`, as it is) | 121 µs |

From this followed estimates, to be checked as each step is built:

| | Estimate |
| --- | --- |
| Connecting to a site whose chain is RSA | 0.2 to 0.3 s |
| Connecting to one with three P-384 signatures, such as Wikipedia | about 1 s |
| Downloading | 0.7 to 1 MB a second |

## Decisions

| | Recommended | Instead |
| --- | --- | --- |
| **A. Which cryptography?** | One of each: TLS 1.3, X25519, ChaCha20-Poly1305, SHA-256. For certificates also SHA-384, ECDSA on P-256 and P-384, and RSA from 2048 bits | Also AES-GCM, which the standard demands of a complete TLS 1.3. No site we tried needs it, and without tables that secrets choose from, which `veiled` forbids, it would be several times slower |
| **B. Where does the trust come from?** | Mozilla's list, as Debian's package `ca-certificates` has it (121 authorities, 130 KB). `make trust` turns it into a file in the repository, `userspace/etc/trust`, which is installed as `/etc/trust` | Trust a site's key when it is first seen. Smaller, but the first visit is unprotected, and sites change their keys every few weeks |
| **C. Where does TLS live?** | In the library, as a module that programs link with. Keys stay in the program that uses them | In the kernel, where a mistake in reading a certificate would endanger everything |
| **D. What does `get` do with redirects?** | Follow up to five, but never from `https` to `http`. Many `http` addresses now only lead to `https` | Say where the page went, as now, and let the user type it |
| **E. Can the checks be switched off?** | No. An authority of one's own can be added to `/etc/trust` by root, which covers tests and private servers | A flag like curl's `-k` |

## The pieces

Each is a module in `userspace/lib/`, in Veil. The names are proposals.

| Module | What it does |
| --- | --- |
| `digest` | SHA-256, and SHA-384 and SHA-512, taken out of `password`; HMAC and HKDF |
| `mist` | ChaCha20-Poly1305, which hides the traffic and notices any change to it |
| `sums` | Calculating with numbers of 256 to 4096 bits, modulo another |
| `rows` | Its inner loops, and those of `pact`, in assembly: they pass a carry from word to word |
| `pact` | X25519, with which both sides agree on a key |
| `curves` | Checks ECDSA signatures. InvisOS never signs, so nothing secret is in it |
| `seals` | Checks RSA signatures, of both kinds (PKCS #1 v1.5 in certificates, PSS in TLS) |
| `witness` | Reads certificates, and follows the chain to `/etc/trust` |
| `shroud` | TLS itself: `shroud_open` with a connection and a host name, then `shroud_read`, `shroud_write` and `shroud_close`. `shroud_reason` says in words what went wrong |

What has to do with keys is `veiled`, so the compiler refuses to branch on it, or to choose an element by it. Long multiplication needs the upper half of a product
and the carry. The VM has instructions for both, so no new opcode is needed, but Veil has no words for them: that is why `rows` is in assembly.

## What is checked

A connection is refused, with the reason, unless all of this holds:

- Each certificate is signed by the next one, up to an authority in `/etc/trust`, and today lies between its dates.
- Those that sign others may do so (basic constraints, path length, key usage), and the first one is for servers.
- The host name is in the first one's list of names. `*` stands for one whole part at the left, nothing more.
- There is no critical extension that we don't understand. SHA-1 and RSA keys under 2048 bits aren't accepted.
- The server signs this very conversation with the key of the first certificate, and its closing code is right.
- `/dev/random` gives random numbers. If it doesn't, there is no connection, rather than one with keys that can be guessed.

A download that is cut off before the server says it is done is an error, not a short file.

**What isn't checked:** whether a certificate was revoked, and whether it is in the public logs. Session resumption,
client certificates and post-quantum key exchange are left out too. A wrong clock makes good certificates look expired, so that message shows the date.

**How far to trust it.** This is cryptography written for this project, and no expert has examined it. The VM promises nothing about
how long an instruction takes, so `veiled` alone doesn't rule out that timing gives something away. The manual will say that
it is for downloading pages, not for secrets that matter.

## Order

Each step ends with its tests passing and is committed with its manual chapters.

| Step | What | Done when |
| --- | --- | --- |
| 1 | `digest`, `mist` | The examples in the standards (FIPS 180-4, RFC 4231, 5869, 8439) come out right, and old passwords still work |
| 2 | `sums`, `pact`, `curves`, RSA | The same for RFC 7748, and for signatures made by OpenSSL, good and spoilt; speeds are measured again |
| 3 | `make trust`, `witness` | Good chains pass. Each rule above has a chain that breaks only that rule, and is refused for that reason |
| 4 | `shroud` | Recorded conversations with OpenSSL replay correctly, and are refused when any part is changed |
| 5 | `get` | `internet_test.py` downloads the same bytes as Linux does from several sites, and refuses the bad ones of `badssl.com` |

**Tests without a connection.** A script on Linux makes a test authority, its certificates and recordings of TLS conversations, which are committed. A test
program replays them with fixed random numbers and a fixed date. `make test` therefore needs neither OpenSSL nor a
network, and gives the same result every time. Programs that people use have no way to fix either.

**Step 1 is done.** The session test `secrets` has the examples of the standards and every length up to 300 bytes for the hashes and 200 for the
cipher, also with texts that were changed. What it expects comes from Python's libraries, not from our own code. Hiding or lifting takes
0.6 ms for each KiB, so 1.6 MB a second before the network and the rest of TLS; SHA-256 takes 1.6 ms for each KiB. Hashing a password takes as long as before.

**Step 2 is done.** The disk test `signatures` has 697 cases: the examples of RFC 7748 and 6979, sums with words where carries easily go wrong, points that
are the same, opposite or infinitely far away, and signatures that are spoilt or only look right. `scripts/signatures.py` made them, and
the answers are OpenSSL's, or plain arithmetic's in Python. Measured on the Linux VM:

| | Time |
| --- | --- |
| X25519, which a connection needs twice | 24 ms |
| An ECDSA signature on P-256 | 51 ms |
| On P-384 | 127 ms |
| An RSA signature with 2048 bits | 8 to 10 ms |
| With 4096 bits | 29 to 32 ms |

Connecting to Wikipedia, with three signatures on P-384 and one on P-256, should therefore take about half a second, and not one as estimated above.

**Step 3 is done.** The disk test `certificates` has 257 cases, which `scripts/certificates.py` made: good chains, among them those of ten real
web sites, and others that break one rule each. It checks that each is refused for the right reason. `openssl verify` judged nearly all of them too, and the script
has the reason wherever it says something else. One more test changes every seventh byte of a chain and cuts it off at every
place, and nothing of that may pass. Then every check in `witness`, and each part of those that have several, was taken out, one at a time: 160 in all. The cases notice 144. The other 16
make no difference to the answer, because a later check refuses the same; most of them keep it from going past the end of what is there.

`/etc/trust` is text, with each certificate between `BEGIN` and `END` as everybody writes them, so root can add one with `cat mine.pem >> /etc/trust`. An update
of InvisOS replaces Mozilla's part and keeps what is below the line that says so. Reading the file takes 50 ms. Measured with that, on the Linux VM:

| Chain | Time |
| --- | --- |
| `en.wikipedia.org`, ECDSA up to P-384 | 0.5 s |
| `www.debian.org`, RSA | 0.2 s |
| `www.google.com`, RSA | 0.2 s |

Where the standard leaves a choice, `witness` is strict:

- Limits on the names that an authority may sign for (name constraints) aren't checked, so a chain with such limits is refused, also when they aren't critical.
- An authority for "any purpose" isn't one for servers. One that says nothing about purposes is.
- Names of authorities are compared byte for byte, as they are written.
- What isn't written exactly as DER demands is refused, even where OpenSSL lets it pass.
- One of the 121 authorities has a key for the curve P-521, which we can't check. What it signed is refused.

Mozilla trusts some authorities only for certificates from before a certain day. Debian's package doesn't say which, so InvisOS doesn't know it either.

**Step 4 is done.** The disk test `conversations` has 210 cases, which `scripts/conversations.py` made. 15 are recorded with OpenSSL's server:
each kind of key, a page in several records, messages in many small ones, filled records, new keys in the middle, a question for our
certificate, and servers that can't do what we need. In the others a server written for the test breaks one rule each, or does something unusual that is allowed. The
script calculates both sides in Python, so the test also compares every byte that InvisOS sends, down to the alert with which it
refuses. OpenSSL's client talked to the same server. In 15 cases it thinks otherwise, mostly because it lets pass what the standard forbids; the script says why
in each. One more test changes every eleventh byte of a conversation, and cuts it off in many places; before it was committed it also ran with every byte and every place.

Then every check in `shroud`, and those in `witness` for the server's own signature, were taken out, one at a time: 139 in all. The test notices 112. The other 27 make no
difference to the answer: a connection that was refused stays refused, and later checks refuse the same.

A program of its own, which isn't in the repository, then connected to real sites: all 19 with TLS 1.3 that were tried worked. Measured on the Linux VM, with the way through the network:

| | Time |
| --- | --- |
| Connecting to `www.python.org`, RSA | 0.2 s |
| To `github.com` | 0.5 s |
| To `en.wikipedia.org`, ECDSA up to P-384 | 0.9 s |
| Downloading, such as 1.4 MB from `www.cloudflare.com` | 0.5 to 0.8 MB a second |

Where the standard leaves a choice, or others are less strict, `shroud` does this:

- If the server wants to begin again (HelloRetryRequest), the connection is refused. We offer only one kind of key, so a server could only want its cookie back.
- A server that asks for our certificate is told that we have none, as the standard wants.
- Tickets for resuming a session are thrown away. New keys (KeyUpdate) are accepted, and ours renewed if the server asks for that.
- One message may have 64 KiB. Records that say another version than 1.2, as they all should, are refused.

Two things matter for step 5. `www.google.com` ends its answer to HTTP/1.0 without saying so in TLS, so `get` must know from the header how long a page is, or call it
cut off. And the bad examples at `badssl.com` only have TLS 1.2: they are refused, but not for what is wrong with their certificates, so
the test needs others.

**Step 5 is done.** A new module, `errand`, fetches pages for `get`, and for the browser of `docs/MEDIUM.md` later. It asks with HTTP/1.1, so servers
say how long a page is, or send it in chunks that end with an empty one. It follows five redirects, never from `https` to `http`, and a page that is cut off is an error. The disk test `errands`
has 248 cases, with a web server inside InvisOS that gives right, odd and broken answers, once in large pieces and once three bytes at a time.

`scripts/internet_test.py` downloads six files from five sites, the same as Linux does, byte for byte. Instead of `badssl.com` it has servers of its own, which are
refused for what is wrong with them: a certificate that is too old, too new, for another name, by nobody we know or by somebody else than it says, or only TLS 1.2.
The article about ghosts in Wikipedia, 802 KB, took 1.4 seconds in all, and differs from what Linux got only where Wikipedia writes a new number into every page.

## Risks

| Risk | What we do |
| --- | --- |
| Long numbers are too slow | They were in step 2, before anything depended on them, and are fast enough with their inner loops in assembly |
| A check is missing, and everything seems to work | Step 3 tests each rule by breaking it |
| A server sends nonsense to confuse us | Every length is checked against what is there. Veil's checks on arrays stay on, except in the arithmetic |
| The list of authorities grows old | `make trust` renews it, and the file says which version it comes from |
| The 16 MB disks of the tests are nearly full | Each test that needs it gets a bigger disk, as `veil` did in step 1 |
