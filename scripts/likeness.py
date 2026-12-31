#!/usr/bin/env python3
"""Makes the cases of tests/disk/likenesses: pictures of every kind of PNG, JPEG and GIF, and the pixels that others read in
them. Run it by hand, only to change them; it needs Pillow and cjpeg (libjpeg-turbo), which read and write them.

Usage: likeness.py tests/disk/likenesses/files

Each line of files/cases is a picture and what sight should make of it: NAME WIDTH HEIGHT BACKDROP, then the result,
the size of the picture, and a sum of the pixels (FNV-1a, of 0xAARRGGBB in the order of the bytes in memory). A size of 0 is
the picture's own; a backdrop of -1 is none.

Where the pixels come from: Pillow, which uses libjpeg-turbo with its usual settings for JPEG, as Chromium does. For the PNGs
made here the pixels are the samples they were made from, as libpng reads them: Pillow compares a grey that can be seen through
with greys that it has already made 8 bits deep. Sixteen bits become 8 by taking the high byte, as libpng's strip_16 does. JPEG
with arithmetic coding is refused, as Chromium refuses it. A smaller size is the mean of the pixels that fall on each, which is
our own rule, worked out here from Pillow's pixels.

Of a GIF it is the first picture on its screen, and what that leaves free is transparent, as in Chromium, which read all of them so when they were made; Pillow only checks the
colours that can be seen, since it fills the rest with a colour of its own."""
import io
import os
import random
import struct
import subprocess
import sys
import zlib

from PIL import Image

OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
r = random.Random(7)
cases = []
pixels_of = {}               # of each picture, at its own size


def scene(w, h):
    im = Image.new('RGB', (w, h))
    px = im.load()
    for y in range(h):
        for x in range(w):
            v = (x * 255 // max(w - 1, 1), y * 255 // max(h - 1, 1), (x * y) % 256)
            if (x // 5 + y // 7) % 3 == 0:
                v = (250, 240, 10)
            px[x, y] = tuple(min(255, max(0, c + r.randrange(-30, 31))) for c in v)
    return im


def argb_of(im):
    """Pixels as 0xAARRGGBB numbers, row by row"""
    return [a << 24 | rr << 16 | g << 8 | b for (rr, g, b, a) in im.convert('RGBA').get_flattened_data()]


def made(pixels, w, h, ow, oh, backdrop):
    """What sight makes: laid on the backdrop, then the mean of what falls on each pixel"""
    if backdrop >= 0:
        def laid(c):
            a = c >> 24
            if a == 255:
                return c
            out = 0xff000000
            for s in (0, 8, 16):
                out |= ((c >> s & 255) * a + (backdrop >> s & 255) * (255 - a) + 127) // 255 << s
            return out
        pixels = [laid(c) for c in pixels]
    if (ow, oh) == (w, h):
        return pixels
    sums = [[0] * 4 for _ in range(ow * oh)]
    falls = [0] * ow
    for x in range(w):
        falls[x * ow // w] += 1
    rows = [0] * oh
    for y in range(h):
        rows[y * oh // h] += 1
        for x in range(w):
            c = pixels[y * w + x]
            s = sums[y * oh // h * ow + x * ow // w]
            for i in range(4):
                s[i] += c >> (8 * i) & 255
    out = []
    for y in range(oh):
        for x in range(ow):
            n = falls[x] * rows[y]
            out.append(sum((s + n // 2) // n << (8 * i) for i, s in enumerate(sums[y * ow + x])))
    return out


def fnv(pixels):
    h = 0xcbf29ce484222325
    for c in pixels:
        for i in range(4):
            h = ((h ^ (c >> (8 * i) & 255)) * 0x100000001b3) & (2 ** 64 - 1)
    return h & 0xffffffff


def keep(name, data, pixels, size, wanted=(0, 0), backdrop=-1):
    open(os.path.join(OUT, name), 'wb').write(data)
    pixels_of[name] = pixels
    w, h = size
    ow, oh = wanted if wanted != (0, 0) else size
    cases.append('%s %d %d %d 0 %d %d %d' % (name, wanted[0], wanted[1], backdrop, w, h, fnv(made(pixels, w, h, ow, oh, backdrop))))


# PNG written by Pillow
for mode in ['1', 'L', 'LA', 'P', 'RGB', 'RGBA']:
    for size in [(1, 1), (13, 7), (64, 33)]:
        im = scene(*size)
        if mode == 'P':
            im = im.quantize(37)
        elif mode in ('LA', 'RGBA'):
            im = Image.merge(mode, im.convert(mode[:-1]).split() + (Image.linear_gradient('L').resize(size),))
        else:
            im = im.convert(mode)
        b = io.BytesIO()
        im.save(b, 'PNG')
        keep('p_%s_%dx%d.png' % (mode, *size), b.getvalue(), argb_of(Image.open(io.BytesIO(b.getvalue()))), size)


# PNG of our own: every depth and kind, filters at random, interlaced or not, and IDAT in two
def chunk(kind, body):
    return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body))


def png_own(w, h, colour, depth, interlace, trns, palette):
    ch = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[colour]
    if palette:
        samples = [[[r.randrange(len(palette))] for x in range(w)] for y in range(h)]
    else:
        samples = [[[r.randrange(1 << depth) for _ in range(ch)] for x in range(w)] for y in range(h)]
    if trns is not None and colour in (0, 2):
        for _ in range(5):
            samples[r.randrange(h)][r.randrange(w)] = list(trns)
    bpp = max(1, ch * depth // 8)
    passes = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)] if interlace else [(0, 0, 1, 1)]
    raw = b''
    for (x0, y0, dx, dy) in passes:
        xs, ys = list(range(x0, w, dx)), list(range(y0, h, dy))
        if not xs or not ys:
            continue
        prior = None
        for y in ys:
            bits = ''.join(format(v, '0%db' % depth) for x in xs for v in samples[y][x])
            bits += '0' * (-len(bits) % 8)
            row = bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8))
            f, out = r.randrange(5), bytearray()
            for i, c in enumerate(row):
                a = row[i - bpp] if i >= bpp else 0
                b = prior[i] if prior else 0
                cc = prior[i - bpp] if prior and i >= bpp else 0
                if f == 0:
                    p = 0
                elif f == 1:
                    p = a
                elif f == 2:
                    p = b
                elif f == 3:
                    p = (a + b) // 2
                else:
                    pp = a + b - cc
                    pa, pb, pc = abs(pp - a), abs(pp - b), abs(pp - cc)
                    p = a if pa <= pb and pa <= pc else (b if pb <= pc else cc)
                out.append((c - p) & 255)
            raw += bytes([f]) + bytes(out)
            prior = row
    d = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, depth, colour, 0, 0, interlace))
    if palette:
        d += chunk(b'PLTE', b''.join(bytes(c) for c in palette))
    if trns is not None:
        d += chunk(b'tRNS', bytes(trns) if colour == 3 else struct.pack('>H', trns[0]) if colour == 0 else struct.pack('>HHH', *trns))
    z = zlib.compress(raw, 9)
    d += chunk(b'IDAT', z[:len(z) // 2]) + chunk(b'IDAT', z[len(z) // 2:]) + chunk(b'IEND', b'')

    def eight(v):
        return v >> 8 if depth == 16 else v * 255 // ((1 << depth) - 1)
    pixels = []
    for y in range(h):
        for x in range(w):
            s = samples[y][x]
            if colour == 3:
                rr, g, b = palette[s[0]]
                a = trns[s[0]] if trns and s[0] < len(trns) else 255
            elif colour in (0, 4):
                rr = g = b = eight(s[0])
                a = eight(s[1]) if colour == 4 else (0 if trns and s[0] == trns[0] else 255)
            else:
                rr, g, b = (eight(v) for v in s[:3])
                a = eight(s[3]) if colour == 6 else (0 if trns and s == list(trns) else 255)
            pixels.append(a << 24 | rr << 16 | g << 8 | b)
    if not (colour == 0 and (depth < 8 and trns or depth == 16)):
        assert pixels == argb_of(Image.open(io.BytesIO(d))), 'Pillow reads it otherwise'
    return d, pixels


for colour, depths in [(0, [1, 2, 4, 8, 16]), (2, [8, 16]), (3, [1, 2, 4, 8]), (4, [8, 16]), (6, [8, 16])]:
    for depth in depths:
        for interlace in (0, 1):
            for size in [(3, 2), (35, 21)]:
                pal = [(r.randrange(256), r.randrange(256), r.randrange(256)) for _ in range(min(1 << depth, 20))] if colour == 3 else None
                trns = None
                if colour == 3 and size[0] > 3:
                    trns = [r.randrange(256) for _ in range(len(pal) // 2)]
                if colour == 0 and size[0] > 3 and depth != 16:
                    trns = [r.randrange(1 << depth)]
                if colour == 2 and size[0] > 3 and depth == 8:
                    trns = [1, 2, 3]
                d, pixels = png_own(*size, colour, depth, interlace, trns, pal)
                keep('o_%d_%d_%d_%dx%d.png' % (colour, depth, interlace, *size), d, pixels, size)


# JPEG made by cjpeg, read by Pillow
def cjpeg(im, args):
    b = io.BytesIO()
    im.save(b, 'PPM')
    return subprocess.run(['cjpeg'] + args, input=b.getvalue(), capture_output=True, check=True).stdout


n = 0
jpeg_names = {}
for size in [(1, 1), (17, 9), (33, 31), (101, 67)]:
    im = scene(*size)
    for args in [[], ['-sample', '1x1'], ['-sample', '2x1'], ['-sample', '1x2'], ['-sample', '2x2'], ['-sample', '4x1'],
                 ['-sample', '1x4'], ['-grayscale'], ['-rgb'], ['-progressive'], ['-progressive', '-sample', '1x1'],
                 ['-progressive', '-grayscale'], ['-restart', '1B'], ['-restart', '1', '-sample', '2x2'], ['-optimize'],
                 ['-quality', '100'], ['-quality', '5'], ['-quality', '100', '-progressive'], ['-arithmetic']]:
        n += 1
        d = cjpeg(im, args)
        name = 'j%03d_%dx%d.jpg' % (n, *size)
        jpeg_names[size, ' '.join(args)] = name
        if args == ['-arithmetic']:
            open(os.path.join(OUT, name), 'wb').write(d)
            cases.append('%s 0 0 -1 -4 0 0 0' % name)
            continue
        keep(name, d, argb_of(Image.open(io.BytesIO(d))), size)

# GIF packed by our own LZW: every number of colours, a palette for all or for one, interlaced or not, a picture that covers only a
# part of its screen, one that is larger than it, long pictures whose table fills up, and what comes before the picture
q = random.Random(11)


def lzw(indices, least, clears):
    """clears: begin a new table when it is full; otherwise go on with the full one, as the format allows"""
    clear, bits, count, out = 1 << least, 0, 0, bytearray()
    table, width = {(i,): i for i in range(clear)}, least + 1
    free = clear + 2

    def put(code):
        nonlocal bits, count
        bits |= code << count
        count += width
        while count >= 8:
            out.append(bits & 255)
            bits >>= 8
            count -= 8
    put(clear)
    run = ()
    for c in indices:
        if run + (c,) in table:
            run += (c,)
            continue
        put(table[run])
        if free < 4096:
            table[run + (c,)] = free
            free += 1
            if free > 1 << width and width < 12:
                width += 1
        elif clears:
            put(clear)
            table, width, free = {(i,): i for i in range(clear)}, least + 1, clear + 2
        run = (c,)
    put(table[run])
    # The reader has one code more in its table by now.
    if free < 4096 and free + 1 > 1 << width and width < 12:
        width += 1
    put(clear + 1)
    if count:
        out.append(bits & 255)
    return bytes(out)


def blocks(data, most=255):
    return b''.join(bytes([len(data[i:i + most])]) + data[i:i + most] for i in range(0, len(data), most)) + b'\0'


def gif_own(screen, size, at, depth, local, interlace, clear, noisy, clears=True, more=False, most=255):
    w, h = size
    colours = [tuple(q.randrange(256) for _ in range(3)) for _ in range(1 << depth)]
    others = [tuple(q.randrange(256) for _ in range(3)) for _ in range(1 << depth)]
    pic = [[q.randrange(1 << depth) if noisy else (x // 3 + y // 2) % (1 << depth) for x in range(w)] for y in range(h)]
    rows = list(range(h))
    if interlace:
        rows = [*range(0, h, 8), *range(4, h, 8), *range(2, h, 4), *range(1, h, 2)]
    flat = b''.join(bytes(c) for c in colours)
    d = b'GIF89a' + struct.pack('<HHBBB', *screen, 0 if local else 0x80 | depth - 1, 0, 0) + (b'' if local else flat)
    d += b'!\xfe' + blocks(b'a comment, with , and ! in it') + b'!\xff\x0bNETSCAPE2.0\x03\x01\0\0\0'
    if clear is not None:
        d += b'!\xf9\x04' + bytes([1, 10, 0, clear]) + b'\0'
    least = max(depth, 2)

    def picture(rows_of, at, size, flags, own):
        return b',' + struct.pack('<HHHHB', *at, *size, flags) + own + bytes([least]) + blocks(lzw(rows_of, least, clears), most)
    d += picture([v for y in rows for v in pic[y]], at, size, (0x40 if interlace else 0) | (0x80 | depth - 1 if local else 0), flat if local else b'')
    if more:
        d += b'!\xf9\x04\x05\x0a\0\0\0' + picture([0] * (w * h), at, size, 0x80 | depth - 1, b''.join(bytes(c) for c in others))
    d += b';'
    # As in Chromium, the screen grows if the first picture doesn't fit.
    W, H = max(screen[0], w + at[0]), max(screen[1], h + at[1])
    pixels = [0] * (W * H)
    for y in range(h):
        for x in range(w):
            if pic[y][x] != clear and 0 <= x + at[0] < W and 0 <= y + at[1] < H:
                rr, g, b = colours[pic[y][x]]
                pixels[(y + at[1]) * W + x + at[0]] = 0xff000000 | rr << 16 | g << 8 | b
    im = Image.open(io.BytesIO(d))
    assert im.size == (W, H)
    for mine, theirs in zip(pixels, argb_of(im)):
        assert mine >> 24 == 0 or mine == theirs, 'Pillow reads it otherwise'
    return d, pixels, (W, H)


n = 0
gif_names = []
for depth in range(1, 9):
    for interlace in (0, 1):
        for how in [dict(local=0, clear=None, noisy=1), dict(local=1, clear=1, noisy=0)]:
            n += 1
            d, pixels, size = gif_own((37, 23), (37, 23), (0, 0), depth, interlace=interlace, **how)
            keep('g%03d_%d.gif' % (n, depth), d, pixels, size)
for screen, size, at, more in [((40, 30), (17, 11), (5, 9), dict()), ((40, 30), (17, 11), (5, 9), dict(more=True)), ((10, 10), (17, 11), (0, 0), dict()),
                               ((0, 0), (9, 5), (0, 0), dict()), ((20, 20), (15, 15), (12, 13), dict()), ((1, 1), (1, 1), (0, 0), dict()),
                               ((150, 120), (150, 120), (0, 0), dict()), ((150, 120), (150, 120), (0, 0), dict(clears=False)),
                               ((31, 1), (31, 1), (0, 0), dict()), ((3, 29), (3, 29), (0, 0), dict(most=1))]:
    for interlace in (0, 1):
        n += 1
        d, pixels, whole = gif_own(screen, size, at, 7, 0, interlace, 3, 1, **more)
        keep('g%03d_7.gif' % n, d, pixels, whole)
for size in [(1, 1), (64, 33), (130, 90)]:
    b = io.BytesIO()
    scene(*size).quantize(200).save(b, 'GIF')
    keep('gp_%dx%d.gif' % size, b.getvalue(), argb_of(Image.open(io.BytesIO(b.getvalue()))), size)
# Shown as far as it goes; Chromium shows so many pixels of it
d, pixels, size = gif_own((60, 40), (60, 40), (0, 0), 4, 0, 0, None, 0)
keep('g_part.gif', d[:len(d) - 100], pixels[:1646] + [0] * (60 * 40 - 1646), size)
keep('g007_2.gif', open(os.path.join(OUT, 'g007_2.gif'), 'rb').read(), pixels_of['g007_2.gif'], (37, 23), (18, 12), 0xf4f4f8)

# Made smaller, and laid on a backdrop
for name, wanted, backdrop in [(jpeg_names[(101, 67), ''], (50, 33), -1), (jpeg_names[(101, 67), '-sample 2x2'], (7, 60), -1),
                               (jpeg_names[(101, 67), '-progressive'], (1, 1), -1),
                               ('p_RGBA_64x33.png', (20, 11), 0xf4f4f8), ('o_6_8_1_35x21.png', (35, 21), 0xf4f4f8),
                               ('o_3_4_0_35x21.png', (12, 21), 0), ('o_0_16_1_35x21.png', (34, 20), 0x123456)]:
    data = open(os.path.join(OUT, name), 'rb').read()
    keep(name, data, pixels_of[name], Image.open(io.BytesIO(data)).size, wanted, backdrop)

open(os.path.join(OUT, 'cases'), 'w').write('\n'.join(cases) + '\n')
print(len(cases), 'cases')
