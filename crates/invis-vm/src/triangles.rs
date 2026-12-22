//! Triangles, for pictures of things in space: with a texture that is seen at an angle as it should be, and with a
//! depth for each pixel, so that what is nearer hides what is further away. docs/ISA.md has the exact sums.

use crate::draw::{MOST, Picture, Row, Screen, mix};
use crate::{Access, Trap, Vm};

/// Triangles in a command.
pub const COUNT: u64 = 4096;
/// Bytes of a triangle: three corners of six numbers each, and a colour.
pub const TRIANGLE: usize = 152;
/// In the colour: it only shows if its corners go round like a clock.
const ONE_SIDED: u64 = 1 << 32;

/// Where a corner may be, in pixels, and in its texture.
const FAR: f64 = 16_777_216.0;

/// The part of a picture that may change, from the left and the top up to the right and the bottom.
#[derive(Clone, Copy)]
pub(crate) struct Part {
    pub left: u64,
    pub top: u64,
    pub right: u64,
    pub bottom: u64,
}

pub(crate) struct Triangles {
    pub list: u64,
    pub count: u64,
    pub to: Picture,
    /// Four bytes for each pixel of `to`, larger if nearer; or 0.
    pub depth: u64,
    pub texture: Option<Picture>,
    pub part: Part,
    /// What a pixel without light has.
    pub dark: u32,
    pub strength: u32,
}

#[derive(Clone, Copy)]
struct Corner {
    /// In sixteenths of a pixel.
    x: i64,
    y: i64,
    near: f64,
    u: f64,
    v: f64,
    light: f64,
}

struct Triangle {
    corners: [Corner; 3],
    colour: u32,
    one_sided: bool,
}

/// The largest whole number that isn't above x.
#[inline(always)]
fn floor(x: f64) -> i64 {
    let n = x as i64;
    n - i64::from(n as f64 > x)
}

impl Triangle {
    /// None if one of the numbers is no number, or too large.
    fn read(bytes: &[u8; TRIANGLE]) -> Option<Triangle> {
        let field = |n: usize| u64::from_le_bytes(bytes[8 * n..8 * n + 8].try_into().unwrap());
        let mut corners = [Corner { x: 0, y: 0, near: 0.0, u: 0.0, v: 0.0, light: 0.0 }; 3];
        for (i, corner) in corners.iter_mut().enumerate() {
            let [x, y, near, u, v, light] = [0, 1, 2, 3, 4, 5].map(|n| f64::from_bits(field(6 * i + n)));
            let within = |n: f64, most: f64| n >= -most && n <= most;
            if !within(x, FAR) || !within(y, FAR) || !(near > 0.0 && near <= 1.0) {
                return None;
            }
            if !within(u, FAR) || !within(v, FAR) || !(0.0..=1.0).contains(&light) {
                return None;
            }
            *corner = Corner { x: floor(x * 16.0), y: floor(y * 16.0), near, u: u * near, v: v * near, light };
        }
        let colour = field(18);
        (colour < 2 * ONE_SIDED).then_some(Triangle {
            corners,
            colour: colour as u32,
            one_sided: colour & ONE_SIDED != 0,
        })
    }
}

/// A value that changes evenly over a triangle: what it is at the first corner, and how much more it is a
/// sixteenth of a pixel to the right, and down.
#[derive(Clone, Copy)]
struct Slope {
    first: f64,
    right: f64,
    down: f64,
}

/// One side of a triangle: above 0 inside. A pixel exactly on it belongs to the triangle on its right or below.
struct Side {
    /// At the middle of the first pixel of the row, plus 1 if pixels on it belong to this triangle.
    value: i64,
    right: i64,
    down: i64,
}

impl Side {
    /// `x` and `y` are the middle of the first pixel.
    fn new(from: Corner, to: Corner, x: i64, y: i64) -> Side {
        let (across, down) = (to.x - from.x, to.y - from.y);
        let ours = down < 0 || down == 0 && across > 0;
        Side { value: across * (y - from.y) - down * (x - from.x) + i64::from(ours), right: -16 * down, down: 16 * across }
    }

    /// Of `count` pixels in the row, those from the first number up to the second are inside.
    #[inline(always)]
    fn narrow(&self, begin: &mut i64, end: &mut i64) {
        if self.right > 0 {
            // The first with value + n * right >= 1
            if self.value < 1 {
                *begin = (*begin).max((-self.value) / self.right + 1);
            }
        } else if self.value < 1 {
            *end = 0;
        } else if self.right < 0 {
            *end = (*end).min((self.value - 1) / -self.right + 1);
        }
    }
}

impl Vm<'_> {
    /// Nothing is drawn before it is sure that all of it can be.
    pub(crate) fn draw_triangles(
        &mut self,
        all: &Triangles,
        rows: &mut [Row; 3],
        screen: &mut Option<Screen<'_>>,
    ) -> Result<(), Trap> {
        let mut bytes = [0; TRIANGLE];
        for i in 0..all.count {
            self.load_bytes(all.list.wrapping_add(i * TRIANGLE as u64), &mut bytes)?;
            Triangle::read(&bytes).ok_or(Trap::IllegalInstruction)?;
        }
        if let Some(texture) = all.texture {
            self.check(texture.address, 4 * texture.width * texture.height, Access::Read)?;
        }
        let part = all.part;
        let depth = Picture { address: all.depth, ..all.to };
        for picture in [all.to, depth] {
            if picture.address != 0 {
                for y in part.top..part.bottom {
                    self.check(picture.at(part.left, y, 4), 4 * (part.right - part.left), Access::Write)?;
                }
            }
        }
        for i in 0..all.count {
            self.load_bytes(all.list.wrapping_add(i * TRIANGLE as u64), &mut bytes)?;
            // It was good before, unless the list lies in a picture that has changed.
            if let Some(triangle) = Triangle::read(&bytes) {
                self.draw_triangle(all, &triangle, rows, screen)?;
            }
        }
        Ok(())
    }

    fn draw_triangle(
        &mut self,
        all: &Triangles,
        triangle: &Triangle,
        rows: &mut [Row; 3],
        screen: &mut Option<Screen<'_>>,
    ) -> Result<(), Trap> {
        let [a, mut b, mut c] = triangle.corners;
        let mut size = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if size == 0 || size < 0 && triangle.one_sided {
            return Ok(());
        }
        if size < 0 {
            (b, c, size) = (c, b, -size);
        }

        // The pixels whose middle can be inside
        let least = |a: i64, b: i64, c: i64| (a.min(b).min(c) + 7) >> 4;
        let most = |a: i64, b: i64, c: i64| ((a.max(b).max(c) - 8) >> 4) + 1;
        let left = least(a.x, b.x, c.x).max(all.part.left as i64);
        let top = least(a.y, b.y, c.y).max(all.part.top as i64);
        let right = most(a.x, b.x, c.x).min(all.part.right as i64);
        let bottom = most(a.y, b.y, c.y).min(all.part.bottom as i64);
        if left >= right || top >= bottom {
            return Ok(());
        }

        let slope = |at: fn(&Corner) -> f64| {
            let (first, to_b, to_c) = (at(&a), at(&b) - at(&a), at(&c) - at(&a));
            Slope {
                first,
                right: (to_b * (c.y - a.y) as f64 - to_c * (b.y - a.y) as f64) / size as f64,
                down: (to_c * (b.x - a.x) as f64 - to_b * (c.x - a.x) as f64) / size as f64,
            }
        };
        let (near, u, v) = (slope(|c| c.near), slope(|c| c.u), slope(|c| c.v));
        let light = slope(|c| c.light);
        let flat = b.light == a.light && c.light == a.light;

        let (x, y) = (16 * left + 8, 16 * top + 8);
        let mut sides = [Side::new(a, b, x, y), Side::new(b, c, x, y), Side::new(c, a, x, y)];
        let across = |size: u64| if size.is_power_of_two() { size as i64 - 1 } else { 0 };
        let masks = all.texture.map_or((0, 0), |t| (across(t.width), across(t.height)));
        let around = |n: i64, mask: i64, size: u64| {
            (if mask != 0 { n & mask } else { n.rem_euclid(size as i64) }) as u64
        };
        let depth = Picture { address: all.depth, ..all.to };
        let [pixels, depths, _] = rows;

        for row in top..bottom {
            let (mut begin, mut end) = (0, right - left);
            for side in &mut sides {
                side.narrow(&mut begin, &mut end);
                side.value += side.down;
            }
            if begin >= end {
                continue;
            }
            let (first, count) = ((left + begin) as u64, (end - begin) as usize);
            let (pixels, depths) = (&mut pixels[..count], &mut depths[..count]);
            let at = all.to.at(first, row as u64, 4);
            let seen = (row as u64 * all.to.width + first) as usize;
            match screen {
                Some(screen) if all.to.address == 0 => pixels.copy_from_slice(&screen.pixels[seen..seen + count]),
                _ => self.load_pixels(at, pixels)?,
            }
            let depth_at = depth.at(first, row as u64, 4);
            if all.depth != 0 {
                self.load_pixels(depth_at, depths)?;
            }

            let down = (16 * row + 8 - a.y) as f64;
            let begins = |s: &Slope| s.first + down * s.down;
            let (row_near, row_u, row_v, row_light) = (begins(&near), begins(&u), begins(&v), begins(&light));
            let start = 16 * first as i64 + 8 - a.x;
            let mut changed = false;
            for (i, (pixel, held)) in pixels.iter_mut().zip(depths.iter_mut()).enumerate() {
                let far = (start + 16 * i as i64) as f64;
                let nearness = row_near + far * near.right;
                let here = (nearness * 4_294_967_296.0) as u32;
                if here == 0 || all.depth != 0 && here <= *held {
                    continue;
                }
                let texel = match all.texture {
                    None => triangle.colour,
                    Some(texture) => {
                        let away = 1.0 / nearness;
                        let x = around(floor((row_u + far * u.right) * away), masks.0, texture.width);
                        let y = around(floor((row_v + far * v.right) * away), masks.1, texture.height);
                        let texel = self.load(texture.at(x, y, 4), 4)? as u32;
                        if texel >> 24 == 0 {
                            continue;
                        }
                        texel
                    }
                };
                let lit = if flat { a.light } else { row_light + far * light.right };
                let lit = ((lit * 255.0 + 0.5) as u32).min(255);
                let new = mix(all.dark, texel, lit) | 0xff00_0000;
                *pixel = if all.strength == 255 { new } else { mix(*pixel, new, all.strength) };
                *held = here;
                changed = true;
            }
            if !changed {
                continue;
            }
            match screen {
                Some(screen) if all.to.address == 0 => screen.pixels[seen..seen + count].copy_from_slice(pixels),
                _ => self.store_pixels(at, pixels)?,
            }
            if all.depth != 0 {
                self.store_pixels(depth_at, depths)?;
            }
        }
        Ok(())
    }
}

const _: () = assert!(MOST * MOST * 4 < 1 << 32);
