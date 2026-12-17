#!/usr/bin/env python3
"""Makes tests/disk/signatures/files/vectors, which the disk test `signatures` reads inside InvisOS: key
exchanges (RFC 7748) and signatures, made by OpenSSL through Python's `cryptography`, and what must be
refused. Run by hand, only to add cases: the RSA keys are new each time.

Each line is KIND ANSWER and then, in hexadecimal:
  sums  N A B RESULT                  A times B divided by R, A plus B and A minus B, modulo N
  field  A B RESULT                   A plus B, A minus B, A times B, and A, modulo 2**255 - 19
  x25519  SECRET THEIRS RESULT        ANSWER is 0 if the result is all 0
  p256, p384  HASH KEY SIGNATURE      a point (04 x y), and r and s
  rsa, pss  HASH N E SIGNATURE
A line that begins with # says what comes next."""
import hashlib
import random
from pathlib import Path

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, padding, rsa, x25519
from cryptography.hazmat.primitives.asymmetric.utils import Prehashed, decode_dss_signature

HASHES = {"sha256": hashes.SHA256(), "sha384": hashes.SHA384(), "sha512": hashes.SHA512()}
random.seed(25519)
lines = []


def title(text):
    lines.append("# " + text)


def line(kind, answer, *values):
    lines.append(" ".join([kind, str(int(answer)), *(v if isinstance(v, str) else v.hex() for v in values)]))


def extreme(size, top=2**64):
    """A number of that many words, nearly all of which are such that carries go wrong easily."""
    word = lambda: random.choice([0, 1, 2**63, 2**64 - 1, 2**64 - 2, random.randrange(2**64)])
    return sum(word() << 64 * i for i in range(size)) % (top if top > 2**64 else 2**(64 * size))


def sums():
    for size, count in (4, 60), (6, 60), (32, 8), (64, 6):
        title(f"sums with {size} words")
        for _ in range(count):
            n = extreme(size) | 1 | 1 << 64 * size - 1
            a, b = (random.choice([extreme(size, n), n - 1, n - random.randrange(1, 2**64), 0]) for _ in range(2))
            results = a * b * pow(2**(64 * size), -1, n) % n, (a + b) % n, (a - b) % n
            line("sums", 1, *(v.to_bytes(size * 8, "big") for v in (n, a, b)),
                 b"".join(v.to_bytes(size * 8, "big") for v in results))


def fields():
    title("the steps of a key exchange, with numbers at the edges and not reduced")
    p = 2**255 - 19
    edges = [0, 1, 37, p - 1, p, p + 18, 2**255, 2 * p - 1, 2 * p, 2**256 - 38, 2**256 - 1]
    pairs = [(a, b) for a in edges for b in edges]
    pairs += [(extreme(4), extreme(4)) for _ in range(40)]
    for a, b in pairs:
        line("field", 1, a.to_bytes(32, "little"), b.to_bytes(32, "little"),
             b"".join((v % p).to_bytes(32, "little") for v in (a + b, a - b, a * b, a)))


def exchange(secret, theirs, result=None):
    try:
        public = x25519.X25519PublicKey.from_public_bytes(theirs)
        openssl = x25519.X25519PrivateKey.from_private_bytes(secret).exchange(public)
    except ValueError:  # OpenSSL refuses a result of 0
        openssl = bytes(32)
    assert result in (None, openssl)
    result = openssl
    line("x25519", any(result), secret, theirs, result)


def exchanges():
    title("RFC 7748, 5.2 and 6.1")
    h = bytes.fromhex
    exchange(h("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4"),
             h("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c"),
             h("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552"))
    exchange(h("4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d"),
             h("e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493"),
             h("95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957"))
    nine = bytes([9]) + bytes(31)
    exchange(nine, nine, h("422c8e7a6227d7bca1350b3e2bb7279f7897b87bb6854b783c60e80311ae3079"))
    alice = h("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a")
    bob = h("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb")
    shared = h("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742")
    raw = serialization.Encoding.Raw, serialization.PublicFormat.Raw
    for mine, other in (alice, bob), (bob, alice):
        exchange(mine, x25519.X25519PrivateKey.from_private_bytes(other).public_key().public_bytes(*raw), shared)
    title("random, then with extreme words")
    for _ in range(12):
        exchange(random.randbytes(32), random.randbytes(32))
    for _ in range(40):
        exchange(extreme(4).to_bytes(32, "little"), extreme(4).to_bytes(32, "little"))
    title("numbers at the edges, some of them not reduced, and points with which the result is 0")
    p = 2**255 - 19
    low = [0, 1, p - 1, p, p + 1, 2**255 - 1, 2**256 - 1, 2, p - 2, p + 2, 2**255, 2**255 + 9, 2**64 - 1, 2**192 - 1,
           325606250916557431795983626356110631294008115727848805560023387167927233504,
           39382357235489614581723060781553021112529911719440698176882885853963445705823]
    for value in low:
        exchange(random.randbytes(32), value.to_bytes(32, "little"))


def slow_point(p, a, k, point):
    """k times a point; None is the point that is infinitely far away."""
    def add(one, two):
        if one is None or two is None:
            return one or two
        if one[0] == two[0] and (one[1] + two[1]) % p == 0:
            return None
        slope = ((3 * one[0]**2 + a) * pow(2 * one[1], -1, p) if one == two
                 else (two[1] - one[1]) * pow(two[0] - one[0], -1, p))
        x = (slope * slope - one[0] - two[0]) % p
        return x, (slope * (one[0] - x) - one[1]) % p
    total = None
    while k:
        if k & 1:
            total = add(total, point)
        point, k = add(point, point), k >> 1
    return total


def curve(kind, bits, kind_of_curve, p, n, b, default):
    size = bits // 8

    def key_bytes(q):
        return b"\4" + q[0].to_bytes(size, "big") + q[1].to_bytes(size, "big")

    def pair(r, s):
        return r.to_bytes(size, "big") + s.to_bytes(size, "big")

    def openssl(digest, q, r, s):
        """What OpenSSL says, so that the answers aren't ours."""
        from cryptography.exceptions import InvalidSignature
        from cryptography.hazmat.primitives.asymmetric.utils import encode_dss_signature
        name = {32: "sha256", 48: "sha384", 64: "sha512"}[len(digest)]
        try:
            ec.EllipticCurvePublicNumbers(*q, kind_of_curve).public_key().verify(
                encode_dss_signature(r, s), digest, ec.ECDSA(Prehashed(HASHES[name])))
            return True
        except InvalidSignature:
            return False

    g = ec.derive_private_key(1, kind_of_curve).public_key().public_numbers()
    g = g.x, g.y

    title(f"{kind}: RFC 6979 \"sample\", then random keys with each hash")
    for message in b"sample", *(random.randbytes(20) for _ in range(2)):
        private = ec.derive_private_key(default if message == b"sample" else random.randrange(1, n), kind_of_curve)
        numbers = private.public_key().public_numbers()
        q = numbers.x, numbers.y
        for name, algorithm in HASHES.items():
            digest = hashlib.new(name, message).digest()
            r, s = decode_dss_signature(private.sign(message, ec.ECDSA(algorithm, deterministic_signing=True)))
            if message == b"sample" and kind == "p256" and name == "sha256":
                assert f"{r:X}" == "EFD48B2AACB6A8FD1140DD9CD45E81D69D2C877B56AAF991C34D0EA84EAF3716"  # the RFC's
            assert openssl(digest, q, r, s)
            line(kind, 1, digest, key_bytes(q), pair(r, s))
            if message == b"sample":
                line(kind, 1, digest, key_bytes(q), pair(r, n - s))  # is valid too
    title(f"{kind}: a bit changed anywhere, r and s out of range, or no point of the curve")
    good = digest, key_bytes(q), pair(r, s)
    for which in range(3):
        for _ in range(4):
            changed = list(map(bytearray, good))
            at = random.randrange(min(len(changed[which]), size))  # only the start of a long hash counts
            changed[which][at] ^= 1 << random.randrange(8)
            line(kind, 0, *changed)
    for r2, s2 in (0, s), (r, 0), (0, 0), (n, s), (r, n), (s, r), (2**bits - 1, s), (r, 2**bits - 1):
        line(kind, 0, digest, key_bytes(q), pair(r2, s2))
    if r + n < 2**bits:
        line(kind, 0, digest, key_bytes(q), pair(r + n, s))
    for q2 in (0, 0), (q[0], p - 1), (q[1], q[0]), (p, q[1]), (2**bits - 1, q[1]):
        line(kind, 0, digest, key_bytes(q2), pair(r, s))
    line(kind, 0, digest, b"\0" + key_bytes(q)[1:], pair(r, s))
    line(kind, 0, digest, b"\2" + key_bytes(q)[1:], pair(r, s))
    title(f"{kind}: sums of points that are the same, opposite or infinitely far away")
    for d in 1, 2, 3, 4, 5, n - 1, n - 2, n - 3, (n + 1) // 2:
        q = slow_point(p, -3, d, g)
        for how in "random", "same", "opposite", "zero hash", "ones":
            if d not in (1, n - 1) and how not in ("same", "opposite"):
                continue
            k = random.randrange(1, n)
            r = slow_point(p, -3, k, g)[0] % n
            z = {"random": random.randrange(2**bits), "same": r * d % n, "opposite": -r * d % n, "zero hash": 0,
                 "ones": 2**bits - 1}[how]
            s = pow(k, -1, n) * (z + r * d) % n or 1  # opposite: they cancel out, so there is no signature
            digest = z.to_bytes(size, "big")
            answer = openssl(digest, q, r, s)
            assert answer == (how != "opposite")
            line(kind, answer, digest, key_bytes(q), pair(r, s))

    def points(x, step):
        """Points of the curve, from that x on, up or down."""
        while True:
            square = (x**3 - 3 * x + b) % p
            y = pow(square, (p + 1) // 4, p)
            if y * y % p == square:
                yield x, y
            x += step * random.randrange(1, 1000)

    def with_sum(x, y, r):
        """A signature with that r, and the key with which the sum is that point: (s R - z G) / r."""
        s, z = random.randrange(1, n), random.randrange(2**bits)
        both = slow_point(p, -3, s * pow(r, -1, n) % n, (x, y)), slow_point(p, -3, -z * pow(r, -1, n) % n, g)
        slope = (both[1][1] - both[0][1]) * pow(both[1][0] - both[0][0], -1, p)
        qx = (slope**2 - both[0][0] - both[1][0]) % p
        q = qx, (slope * (both[0][0] - qx) - both[0][1]) % p
        return z.to_bytes(size, "big"), q, r, s

    title(f"{kind}: the x of the sum is above the order, so that r is x minus the order")
    for (x, y), _ in zip(points(p - 1, -1), range(4)):
        assert n < x < p
        digest, q, r, s = with_sum(x, y, x - n)
        assert openssl(digest, q, r, s)
        line(kind, 1, digest, key_bytes(q), pair(r, s))
        line(kind, 0, digest, key_bytes(q), pair(r + 1, s))
    title(f"{kind}: r plus the order isn't x, but is the same modulo p, or without what is carried out")
    for above in p, 2**bits:
        for (x, y), _ in zip(points(0, 1), range(3)):
            digest, q, r, s = with_sum(x, y, x + above - n)
            assert 0 < r < n and r != x and not openssl(digest, q, r, s)
            line(kind, 0, digest, key_bytes(q), pair(r, s))
    title(f"{kind}: a key that isn't on the curve, with which all else is right")
    for x, y in (5, 7), (g[0], g[1] + 1), (g[0] - 1, g[1]):
        assert (y * y - x**3 + 3 * x - b) % p and x < n
        # With a hash of 0 and s the same as r the sum is the key itself.
        line(kind, 0, bytes(size), key_bytes((x, y)), pair(x, x))


def rsa_lines():
    message = b"sample"
    number = lambda v: v.to_bytes((v.bit_length() + 7) // 8, "big")
    for bits, exponent in (2048, 65537), (2048, 3), (3072, 65537), (4096, 65537):
        private = rsa.generate_private_key(exponent, bits)
        numbers = private.public_key().public_numbers()
        n, e, size = numbers.n, number(numbers.e), bits // 8
        d = private.private_numbers().d

        def raw(block):
            return pow(int.from_bytes(block, "big"), d, n).to_bytes(size, "big")

        title(f"RSA with {bits} bits and the exponent {exponent}")
        for name, algorithm in HASHES.items():
            digest = hashlib.new(name, message).digest()
            old = private.sign(message, padding.PKCS1v15(), algorithm)
            new = private.sign(message, padding.PSS(padding.MGF1(algorithm), len(digest)), algorithm)
            for kind, seal in ("rsa", old), ("pss", new):
                line(kind, 1, digest, number(n), e, seal)
                line("pss" if kind == "rsa" else "rsa", 0, digest, number(n), e, seal)
                for _ in range(2):
                    changed = bytearray(seal)
                    changed[random.randrange(size)] ^= 1 << random.randrange(8)
                    line(kind, 0, digest, number(n), e, changed)
                line(kind, 0, bytes([digest[0] ^ 1]) + digest[1:], number(n), e, seal)
        if bits != 2048:
            continue
        title("what must be refused though the arithmetic is right")
        digest = hashlib.sha256(message).digest()
        block = pow(int.from_bytes(private.sign(message, padding.PKCS1v15(), hashes.SHA256()), "big"),
                    exponent, n).to_bytes(size, "big")
        assert raw(block) and block.endswith(digest)
        info = block[-51:]
        bad = [b"\0\2" + block[2:],                                    # another kind of block
               b"\1\1" + block[2:] if block[0] else b"\0\1\xfe" + block[3:],  # padding that isn't all ff
               b"\0\1" + b"\xff" * 8 + b"\0" + info + bytes(size - 62),  # the hash too early (Bleichenbacher 2006)
               block[:-52] + b"\xff" + info,                            # no 0 after the padding
               block[:-32 - 4] + b"\4\0" + b"\4\x20" + digest,          # a changed word about the hash
               b"\0\1" + b"\xff" * (size - 3 - 49) + b"\0" + b"\x30\x2f\x30\x0b" + info[4:15] + b"\4\x20" + digest]
        for changed in bad:
            assert len(changed) == size
            line("rsa", 0, digest, number(n), e, raw(changed))
        good = private.sign(message, padding.PSS(padding.MGF1(hashes.SHA256()), 32), hashes.SHA256())
        for salt in 0, 20, 31, 33:
            line("pss", 0, digest, number(n), e,
                 private.sign(message, padding.PSS(padding.MGF1(hashes.SHA256()), salt), hashes.SHA256()))
        line("pss", 0, digest, number(n), e, private.sign(
            message, padding.PSS(padding.MGF1(hashes.SHA384()), 32), hashes.SHA256()))
        opened = pow(int.from_bytes(good, "big"), exponent, n).to_bytes(size, "big")

        def pss(before_salt):
            """PSS by hand (RFC 8017, 9.1.1), with what should be zeros and a 1 before the salt. The first bit isn't used."""
            salt = bytes(range(32))
            inner = hashlib.sha256(bytes(8) + digest + salt).digest()
            part = size - 33
            mask = b"".join(hashlib.sha256(inner + i.to_bytes(4, "big")).digest() for i in range(part // 32 + 1))
            block = bytearray(a ^ b for a, b in zip(before_salt.rjust(part - 32, b"\0") + salt, mask))
            block[0] &= 0x7f
            return raw(bytes(block) + inner + b"\xbc")

        private.public_key().verify(pss(b"\1"), message, padding.PSS(padding.MGF1(hashes.SHA256()), 32), hashes.SHA256())
        line("pss", 1, digest, number(n), e, pss(b"\1"))
        for wrong in b"\0", b"\2", b"\x81", b"\1\1", b"\1" + bytes(size - 33 - 32 - 2) + b"\1":
            line("pss", 0, digest, number(n), e, pss(wrong))
        line("pss", 0, digest, number(n), e, raw(opened[:-1] + b"\xbd"))
        high = bytes([opened[0] | 0x80]) + opened[1:]
        if int.from_bytes(high, "big") < n:
            line("pss", 0, digest, number(n), e, raw(high))
        over = int.from_bytes(good, "big") + n  # the same modulo n
        if over < 2**bits:
            line("pss", 0, digest, number(n), e, over.to_bytes(size, "big"))
        line("pss", 0, digest, number(n), e, b"\0" + good)
        line("pss", 0, digest, number(n), e, good[1:])
        line("pss", 0, digest, number(n - 1), e, good)
        line("pss", 0, digest, number(n), b"\1", opened)
        line("pss", 0, digest, number(n), b"\4", good)
        line("rsa", 0, digest[:20], number(n), e, raw(block))
    title("RSA with a key that is too short")
    private = rsa.generate_private_key(65537, 1024)
    line("rsa", 0, hashlib.sha256(message).digest(), number(private.public_key().public_numbers().n), number(65537),
         private.sign(message, padding.PKCS1v15(), hashes.SHA256()))


def main():
    sums()
    fields()
    exchanges()
    curve("p256", 256, ec.SECP256R1(), 2**256 - 2**224 + 2**192 + 2**96 - 1,
          0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551,
          0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b,
          0xc9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721)
    curve("p384", 384, ec.SECP384R1(), 2**384 - 2**128 - 2**96 + 2**32 - 1,
          0xffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973,
          0xb3312fa7e23ee7e4988e056be3f82d19181d9c6efe8141120314088f5013875ac656398d8a2ed19d2a85c8edd3ec2aef,
          0x6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba9aa47740787137d896d5724e4c70a825f872c9ea60d2edf5)
    rsa_lines()
    target = Path(__file__).resolve().parent.parent / "tests/disk/signatures/files/vectors"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text("\n".join(lines) + "\n")
    print(f"{target}: {sum(not l.startswith('#') for l in lines)} cases")


if __name__ == "__main__":
    main()
