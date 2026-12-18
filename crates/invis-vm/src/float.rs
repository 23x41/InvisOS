//! Floating point for the opcodes FADD to F_TO_F32: IEEE 754 binary64 in the general
//! registers, rounded to nearest with ties to even, with no exceptions and no traps.
//!
//! Adding, subtracting, multiplying, dividing and converting use the host's arithmetic,
//! which IEEE 754 makes exact. `core` has no square root or fused multiply-add, so those
//! are done here with integers. Hosts differ only in which NaN they make, so every NaN
//! that comes out of arithmetic is the same one, [`NAN`]. `docs/ISA.md` says the rest.

/// The NaN that every operation gives when its result is not a number.
pub const NAN: u64 = 0x7ff8_0000_0000_0000;
/// The same, for a 32-bit float.
pub const NAN32: u64 = 0x7fc0_0000;

const SIGN: u64 = 1 << 63;
const EXPONENTS: u64 = 0x7ff;
const FRACTION: u64 = (1 << 52) - 1;
/// The bits of an infinity, without its sign.
const INFINITY: u64 = 0x7ff0_0000_0000_0000;

fn of(x: u64) -> f64 {
    f64::from_bits(x)
}

/// The bits of a result, with one NaN for all. This looks at the bits, since the compiler
/// may treat every NaN as the same, and would make `if x.is_nan() { NAN } else { x }`
/// into `x` alone.
fn bits(x: f64) -> u64 {
    let x = x.to_bits();
    if is_nan(x) { NAN } else { x }
}

fn is_nan(x: u64) -> bool {
    x & !SIGN > INFINITY
}

fn is_infinite(x: u64) -> bool {
    x & !SIGN == INFINITY
}

fn is_zero(x: u64) -> bool {
    x & !SIGN == 0
}

pub fn add(a: u64, b: u64) -> u64 {
    bits(of(a) + of(b))
}

pub fn sub(a: u64, b: u64) -> u64 {
    bits(of(a) - of(b))
}

pub fn mul(a: u64, b: u64) -> u64 {
    bits(of(a) * of(b))
}

pub fn div(a: u64, b: u64) -> u64 {
    bits(of(a) / of(b))
}

/// Changes only the sign bit, as IEEE 754 says; a NaN stays the NaN it was.
pub fn neg(a: u64) -> u64 {
    a ^ SIGN
}

pub fn abs(a: u64) -> u64 {
    a & !SIGN
}

/// How two numbers compare, as flags: equal sets zero, less sets carry, and if either is
/// not a number only overflow is set. Then JZ, JC and JBE are false for a NaN, as `==`,
/// `<` and `<=` are; for `>` and `>=`, compare the other way round.
pub fn compare(a: u64, b: u64) -> (bool, bool, bool) {
    let (x, y) = (of(a), of(b));
    if x.is_nan() || y.is_nan() { (false, false, true) } else { (x == y, x < y, false) }
}

/// Signed integer to float, rounded to nearest.
pub fn from_int(a: u64) -> u64 {
    (a as i64 as f64).to_bits()
}

/// Float to signed integer: the fraction is dropped, numbers beyond the range become the
/// nearest end of it, and NaN becomes 0.
pub fn to_int(a: u64) -> u64 {
    of(a) as i64 as u64
}

/// The low 32 bits of a register as a 32-bit float, made 64-bit; that is always exact.
pub fn from_f32(a: u64) -> u64 {
    bits(f32::from_bits(a as u32) as f64)
}

/// To a 32-bit float, rounded to nearest, in the low 32 bits with the others clear.
pub fn to_f32(a: u64) -> u64 {
    let x = (of(a) as f32).to_bits();
    if x & 0x7fff_ffff > 0x7f80_0000 { NAN32 } else { x.into() }
}

/// A finite number that isn't zero, as sign, integer and exponent: value = m * 2^e,
/// with m below 2^53.
fn unpack(x: u64) -> (bool, u64, i32) {
    let biased = (x >> 52 & EXPONENTS) as i32;
    let fraction = x & FRACTION;
    if biased == 0 {
        (x & SIGN != 0, fraction, -1074)
    } else {
        (x & SIGN != 0, fraction | 1 << 52, biased - 1075)
    }
}

/// Rounds sign * m * 2^e to the nearest float, ties to even. m is below 2^127.
fn round(negative: bool, m: u128, e: i32) -> u64 {
    let sign = if negative { SIGN } else { 0 };
    if m == 0 {
        return sign;
    }
    let length = 128 - m.leading_zeros() as i32;
    // How far to shift right so that 53 bits are left, or fewer if the number is so
    // small that its last bit must be worth 2^-1074.
    let shift = (length - 53).max(-1074 - e);
    let kept: u64 = if shift <= 0 {
        (m << -shift) as u64
    } else if shift >= 128 {
        0
    } else {
        let kept = m >> shift;
        let rest = m & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        (kept + u128::from(rest > half || rest == half && kept & 1 == 1)) as u64
    };
    if kept == 0 {
        return sign;
    }
    // kept * 2^q, where kept has at most 54 bits. Adding kept to the exponent field puts its
    // bit 52 there, which is the hidden bit of a normal number.
    let field = i64::from(e + shift) + 1074;
    if field + (kept >> 52) as i64 >= EXPONENTS as i64 {
        return sign | INFINITY;
    }
    sign | ((field as u64) << 52) + kept
}

/// a * b + c, rounded once.
pub fn fma(a: u64, b: u64, c: u64) -> u64 {
    if is_nan(a) || is_nan(b) || is_nan(c) {
        return NAN;
    }
    let product_negative = (a ^ b) & SIGN != 0;
    if is_infinite(a) || is_infinite(b) {
        if is_zero(a) || is_zero(b) || is_infinite(c) && (c & SIGN != 0) != product_negative {
            return NAN;
        }
        return if product_negative { SIGN | INFINITY } else { INFINITY };
    }
    if is_infinite(c) {
        return c;
    }
    if is_zero(a) || is_zero(b) {
        // The product is an exact zero, so this is exact too, signs of zeros included.
        return bits(of(a) * of(b) + of(c));
    }
    let (_, ma, ea) = unpack(a);
    let (_, mb, eb) = unpack(b);
    // The product, exactly, with its top bit moved to bit 125.
    let mut p = u128::from(ma) * u128::from(mb);
    let mut ep = ea + eb;
    let up = p.leading_zeros() as i32 - 2;
    p <<= up;
    ep -= up;
    if is_zero(c) {
        return round(product_negative, p, ep);
    }
    let (c_negative, mc, ec) = unpack(c);
    let mut q = u128::from(mc);
    let up = q.leading_zeros() as i32 - 2;
    q <<= up;
    let eq = ec - up;
    // Both have their top bit at 125, so the one with the larger exponent is the larger.
    let (big, big_e, big_negative, small, small_e) =
        if eq > ep || eq == ep && q > p { (q, eq, c_negative, p, ep) } else { (p, ep, product_negative, q, eq) };
    // Bring the smaller to the exponent of the larger. What falls off is kept as a single
    // bit at the bottom, which is enough to round right: there are 72 bits below the 53.
    let apart = (big_e - small_e) as u32;
    let small = if apart == 0 {
        small
    } else if apart >= 128 {
        1
    } else {
        small >> apart | u128::from(small & ((1u128 << apart) - 1) != 0)
    };
    let sum = if product_negative == c_negative { big + small } else { big - small };
    if sum == 0 {
        // Equal numbers of opposite signs make +0 when rounding to nearest.
        return 0;
    }
    round(big_negative, sum, big_e)
}

/// The square root, rounded to nearest. -0 stays -0, and below zero there is none.
pub fn sqrt(a: u64) -> u64 {
    if is_nan(a) {
        return NAN;
    }
    if is_zero(a) {
        return a;
    }
    if a & SIGN != 0 {
        return NAN;
    }
    if is_infinite(a) {
        return a;
    }
    let (_, mut m, mut e) = unpack(a);
    let up = m.leading_zeros() as i32 - 11;
    m <<= up;
    e -= up;
    // m is now from 2^52 to 2^53. With an even exponent the root of m * 2^52 has 53 bits.
    if e & 1 != 0 {
        m <<= 1;
        e -= 1;
    }
    let wide = u128::from(m) << 52;
    let root = wide.isqrt();
    // The root is above root + 1/2 exactly when wide - root^2 > root: it can't be equal.
    let up = u128::from(wide - root * root > root);
    round(false, root + up, (e - 52) / 2)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// xorshift64*, so that the cases are the same every time.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        /// Numbers of every kind: special ones, tiny and huge ones, and ordinary ones.
        fn number(&mut self) -> u64 {
            const SPECIAL: [u64; 12] = [
                0,
                SIGN,
                INFINITY,
                SIGN | INFINITY,
                NAN,
                0x7ff0_0000_0000_0001,
                1,
                FRACTION,
                1 << 52,
                0x7fef_ffff_ffff_ffff,
                0x3ff0_0000_0000_0000,
                0x3fef_ffff_ffff_ffff,
            ];
            let r = self.next();
            let sign = r & SIGN;
            match r % 8 {
                0 => SPECIAL[(r >> 8) as usize % SPECIAL.len()] ^ sign,
                // Near 1, so that many meet.
                1 | 2 | 3 => sign | (0x3f0 + (r >> 20) % 32) << 52 | self.next() & FRACTION,
                // Few bits set, to make ties and exact results.
                4 => sign | (0x3f8 + (r >> 20) % 16) << 52 | self.next() & 0xf_ff00_0000_0000 & FRACTION,
                // Tiny or huge
                5 => sign | (r >> 20) % 64 << 52 | self.next() & FRACTION,
                6 => sign | (0x7ff - 1 - (r >> 20) % 64) << 52 | self.next() & FRACTION,
                _ => self.next(),
            }
        }
    }

    fn host(x: f64) -> u64 {
        bits(x)
    }

    #[test]
    fn square_roots_are_rounded_as_the_host_rounds_them() {
        let mut dice = Dice(1);
        for _ in 0..2_000_000 {
            let a = dice.number();
            assert_eq!(sqrt(a), host(of(a).sqrt()), "sqrt {a:#x}");
        }
        // Every exponent, and the squares of numbers and their neighbours
        for e in 0..2047u64 {
            for f in [0, 1, FRACTION, FRACTION / 3] {
                let a = e << 52 | f;
                assert_eq!(sqrt(a), host(of(a).sqrt()), "sqrt {a:#x}");
            }
        }
        for _ in 0..200_000 {
            let r = of(dice.number() & !SIGN).sqrt();
            let square = (r * r).to_bits();
            for a in [square.wrapping_sub(1), square, square + 1] {
                assert_eq!(sqrt(a), host(of(a).sqrt()), "sqrt {a:#x}");
            }
        }
    }

    #[test]
    fn fused_multiply_adds_are_rounded_once_as_the_host_does() {
        let mut dice = Dice(2);
        let check = |a: u64, b: u64, c: u64| {
            assert_eq!(fma(a, b, c), host(of(a).mul_add(of(b), of(c))), "fma {a:#x} {b:#x} {c:#x}");
        };
        for _ in 0..3_000_000 {
            check(dice.number(), dice.number(), dice.number());
        }
        // What nearly cancels the product, which is where rounding once matters most
        for _ in 0..1_000_000 {
            let (a, b) = (dice.number(), dice.number());
            let p = (of(a) * of(b)).to_bits();
            let c = match dice.next() % 4 {
                0 => p ^ SIGN,
                1 => (p ^ SIGN).wrapping_add(1),
                2 => (p ^ SIGN).wrapping_sub(1),
                _ => p ^ SIGN ^ dice.next() & 0xff,
            };
            check(a, b, c);
        }
        // Products exactly halfway between two floats, with a far smaller c that decides
        // which way they go
        for _ in 0..500_000 {
            let a = (0x3c0 + dice.next() % 128) << 52 | dice.next() & FRACTION | dice.next() & SIGN;
            let b = (0x3ff + dice.next() % 3) << 52 | 1 << 51;
            let e = (a >> 52 & EXPONENTS) - 60 - dice.next() % 200;
            let c = e << 52 | dice.next() & FRACTION | dice.next() & SIGN;
            check(a, b, c);
            check(b, a, c ^ SIGN);
        }
        // Products that are tiny, so the result is a subnormal number
        for _ in 0..500_000 {
            let a = (0x1f0 + dice.next() % 32) << 52 | dice.next() & FRACTION | dice.next() & SIGN;
            let b = (0x1f0 + dice.next() % 32) << 52 | dice.next() & FRACTION;
            let c = dice.next() % 4 << 50 | dice.next() & 0xffff | dice.next() & SIGN;
            check(a, b, c);
        }
    }

    #[test]
    fn the_rest_is_the_host_with_one_nan() {
        let mut dice = Dice(3);
        for _ in 0..1_000_000 {
            let (a, b) = (dice.number(), dice.number());
            assert_eq!(add(a, b), host(of(a) + of(b)));
            assert_eq!(sub(a, b), host(of(a) - of(b)));
            assert_eq!(mul(a, b), host(of(a) * of(b)));
            assert_eq!(div(a, b), host(of(a) / of(b)));
            let (equal, less, unordered) = compare(a, b);
            assert_eq!(unordered, of(a).is_nan() || of(b).is_nan());
            assert_eq!((equal, less), (of(a) == of(b), of(a) < of(b)));
            let narrow = (of(a) as f32).to_bits();
            assert_eq!(to_f32(a), if narrow & 0x7fff_ffff > 0x7f80_0000 { NAN32 } else { narrow.into() });
            assert_eq!(to_f32(a) >> 32, 0);
            assert_eq!(from_f32(to_f32(a)), host(of(a) as f32 as f64));
        }
        assert_eq!(add(INFINITY, INFINITY | SIGN), NAN);
        assert_eq!(div(0, 0), NAN);
        assert_eq!(div(1 << 52, 0), INFINITY);
        assert_eq!(sub(0, 0), 0);
        assert_eq!(add(SIGN, SIGN), SIGN);
        assert_eq!(neg(NAN), NAN | SIGN);
        assert_eq!(abs(SIGN | INFINITY), INFINITY);
        assert_eq!(from_int(u64::MAX), (-1.0f64).to_bits());
        assert_eq!(from_int(1 << 63), (-9.223_372_036_854_775_808e18f64).to_bits());
        assert_eq!(from_int((1 << 53) + 1), (9_007_199_254_740_992.0f64).to_bits());
        assert_eq!(to_int((-2.75f64).to_bits()), -2i64 as u64);
        assert_eq!(to_int(NAN), 0);
        assert_eq!(to_int(INFINITY), i64::MAX as u64);
        assert_eq!(to_int(SIGN | INFINITY), i64::MIN as u64);
        assert_eq!(to_int(1e300f64.to_bits()), i64::MAX as u64);
        assert_eq!(from_f32(0x7f80_0001), NAN);
        assert_eq!(from_f32(0xffff_ffff_3fc0_0000), 1.5f64.to_bits());
        assert_eq!(to_f32(1e300f64.to_bits()), f32::INFINITY.to_bits().into());
    }
}
