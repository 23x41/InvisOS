#!/usr/bin/env python3
"""Makes the archives of tests/disk/caskets, with what casket must take out of each. Run by hand, only to change them.

    scripts/caskets.py                  the archives of the test
    scripts/caskets.py damage DIR       and 150 damaged ones in DIR, for looking for crashes by hand"""
import gzip, io, random, struct, sys, tarfile, zipfile
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / 'tests/disk/caskets/files'
WHEN = (2026, 12, 29, 12, 0, 0)
random.seed(1)
WORDS = ' '.join(random.choice('bat crypt moth owl raven tomb veil'.split()) for _ in range(900)) + '\n'
NOISE = bytes(random.randrange(256) for _ in range(3000))
LONG = 'deep/' * 30 + 'a-long-name-' * 3 + 'end.txt'
FILES = {'words.txt': WORDS.encode(), 'inner/noise': NOISE, 'inner/empty': b'', LONG: b'at the end of a long name\n'}


def make_zip():
    made = io.BytesIO()
    with zipfile.ZipFile(made, 'w', zipfile.ZIP_DEFLATED) as z:
        def add(name, data, how=zipfile.ZIP_DEFLATED, mode=0o100644):
            info = zipfile.ZipInfo(name, WHEN)
            info.create_system, info.external_attr, info.compress_type = 3, mode << 16, how
            z.writestr(info, data)
        add('inner/', b'', zipfile.ZIP_STORED, 0o40755)
        for name, data in FILES.items():
            add(name, data, zipfile.ZIP_STORED if name == 'inner/noise' else zipfile.ZIP_DEFLATED)
        add('run.sh', b'echo it runs\n', mode=0o100755)
        add('/etc/absolute', b'under the directory, not in /etc\n')
        add('../outside', b'never\n')
        add('inner/../../outside', b'never\n')
        add('link', b'/etc/passwd', mode=0o120777)
        add('squeezed', WORDS.encode(), zipfile.ZIP_BZIP2)
        add('caf\u00e9', b'a letter that is not ASCII\n')
    data = bytearray(made.getvalue())
    return bytes(data)


def make_tar(how):
    made = io.BytesIO()
    with tarfile.open(fileobj=made, mode='w', format=how) as t:
        def add(name, data=b'', kind=tarfile.REGTYPE, mode=0o644, link=''):
            info = tarfile.TarInfo(name)
            info.size, info.type, info.mode, info.linkname, info.mtime = len(data), kind, mode, link, 1798545600
            t.addfile(info, io.BytesIO(data))
        add('inner', kind=tarfile.DIRTYPE, mode=0o755)
        for name, data in FILES.items():
            add(name, data)
        add('run.sh', b'echo it runs\n', mode=0o755)
        add('/etc/absolute', b'under the directory, not in /etc\n')
        add('../outside', b'never\n')
        add('inner/link', kind=tarfile.SYMTYPE, link='/tmp')
        add('inner/link/through', b'through a link that was not made\n')
    return made.getvalue()


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    z = make_zip()
    tar = make_tar(tarfile.GNU_FORMAT)
    cases = {
        'all.zip': z,
        'gnu.tar.gz': gzip.compress(tar, 9, mtime=0),
        'pax.tgz': gzip.compress(make_tar(tarfile.PAX_FORMAT), 6, mtime=0),
        'plain.tar': tar[:20480],
        'words.gz': gzip.compress(WORDS.encode()[:2000], 9, mtime=0) + gzip.compress(WORDS.encode()[2000:], 9, mtime=0),
        'cut.zip': z[:-40],
        'cut.gz': gzip.compress(WORDS.encode(), 9, mtime=0)[:-30],
    }
    broken = bytearray(z)
    at = broken.find(b'words.txt') + 60
    broken[at] ^= 0x55
    cases['broken.zip'] = bytes(broken)
    cases['letter.zip'] = b'Dear reader, this is only a letter.\n' * 20
    for name, data in cases.items():
        (OUT / name).write_bytes(data)
    for name in ('words.txt', 'inner/noise'):
        (OUT / Path(name).name).write_bytes(FILES[name])
    if sys.argv[1:2] == ['damage']:
        where = Path(sys.argv[2])
        where.mkdir(parents=True, exist_ok=True)
        raw = {'z': z, 't': tar, 'g': cases['gnu.tar.gz'], 'p': make_tar(tarfile.PAX_FORMAT)}
        for n in range(150):
            kind = random.choice('zzztgp')
            data = bytearray(raw[kind])
            for _ in range(random.choice([1, 2, 8])):
                spot = random.randrange(len(data))
                if kind == 'z' and random.random() < .7:        # most of it is in the list at the end
                    spot = random.randrange(data.find(b'PK\x01\x02'), len(data))
                if kind in 'tp' and random.random() < .7:
                    spot = random.randrange(0, len(data), 512) + random.randrange(512) % 160
                data[min(spot, len(data) - 1)] = random.choice([0, 255, 127, random.randrange(256)])
            if random.random() < .2:
                data = data[:random.randrange(len(data))]
            (where / f'd{n}').write_bytes(data)


main()
