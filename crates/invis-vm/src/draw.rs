//! The display: it runs a list of drawing commands that lies in a program's memory. All the
//! memory that they name goes through the page table, as if the program itself read or wrote
//! it. docs/ISA.md describes the commands and the exact sums.

use crate::triangles::{self, Part, Triangles};
use crate::{Access, Devices, Trap, USER_RING, Vm, control};
use core::mem::replace;
use invis_isa::PAGE_SIZE;

/// Bytes of a command: sixteen 8-byte fields.
pub const COMMAND: usize = 128;
/// The widest and highest picture.
pub const MOST: u64 = 4096;
/// FAULT_ACCESS after a command that makes no sense.
pub const WRONG: u64 = 3;

const FILL: u64 = 1;
const COPY: u64 = 2;
const BLEND: u64 = 3;
const SHAPE: u64 = 4;
/// COPY and BLEND from a part of another size.
const STRETCH: u64 = 5;
const STRETCH_BLEND: u64 = 6;
const TRIANGLES: u64 = 7;

/// The pixels of a screen, row by row: blue in the lowest byte, then green and red.
pub struct Screen<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
}

pub(crate) type Row = [u32; MOST as usize];

/// A picture in a program's memory, or the screen if the address is 0.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Picture {
    pub address: u64,
    pub width: u64,
    pub height: u64,
}

impl Picture {
    pub fn at(&self, x: u64, y: u64, size: u64) -> u64 {
        self.address.wrapping_add((y * self.width + x) * size)
    }
}

/// `to` times (255 - amount) plus `from` times amount, divided by 255 and rounded, for each byte.
#[inline(always)]
pub(crate) fn mix(to: u32, from: u32, amount: u32) -> u32 {
    let half = |to: u32, from: u32| {
        let sum = (to & 0xff00ff) * (255 - amount) + (from & 0xff00ff) * amount + 0x800080;
        sum.wrapping_add(sum >> 8 & 0xff00ff) >> 8 & 0xff00ff
    };
    half(to, from) | half(to >> 8, from >> 8) << 8
}

/// a times b, divided by 255 and rounded.
#[inline(always)]
fn part(a: u32, b: u32) -> u32 {
    let product = a * b + 128;
    product + (product >> 8) >> 8
}

impl Vm<'_> {
    /// Runs the commands in `len` bytes at `at`. If one can't be done, it and those after it
    /// aren't, and the control registers say why.
    pub(crate) fn draw(&mut self, at: u64, len: u64, on_screen: bool, devices: &mut impl Devices) -> bool {
        let ring = replace(&mut self.ring, USER_RING);
        let mut rows = [[0; MOST as usize]; 3];
        let mut done = 0;
        let result = loop {
            if done == len {
                break Ok(());
            }
            if len - done < COMMAND as u64 {
                break Err(Trap::IllegalInstruction);
            }
            if let Err(why) = self.draw_one(at.wrapping_add(done), &mut rows, on_screen, devices) {
                break Err(why);
            }
            done += COMMAND as u64;
        };
        self.ring = ring;
        self.control[control::DRAWN] = done;
        if let Err(why) = result {
            let (address, access) = match why {
                Trap::MemoryFault(address, access) => (address, access as u64),
                _ => (0, WRONG),
            };
            self.control[control::FAULT_ADDRESS] = address;
            self.control[control::FAULT_ACCESS] = access;
        }
        result.is_ok()
    }

    /// Nothing is drawn before it is sure that all of it can be.
    fn draw_one(
        &mut self,
        at: u64,
        rows: &mut [Row; 3],
        on_screen: bool,
        devices: &mut impl Devices,
    ) -> Result<(), Trap> {
        let wrong = Trap::IllegalInstruction;
        let mut bytes = [0; COMMAND];
        self.load_bytes(at, &mut bytes)?;
        let mut fields = [0; COMMAND / 8];
        for (field, bytes) in fields.iter_mut().zip(bytes.chunks_exact(8)) {
            *field = u64::from_le_bytes(bytes.try_into().unwrap());
        }
        let [what, to, to_width, to_height, x, y, width, height, from, from_width, from_height, from_x, from_y, colour, strength, rest] =
            fields;
        let (colour, strength) = (colour as u32, strength as u32);
        let mut screen = if on_screen { devices.screen() } else { None };
        let picture = |address, width, height| {
            let picture = match &screen {
                Some(screen) if address == 0 => {
                    Picture { address, width: screen.width as u64, height: screen.height as u64 }
                }
                _ => Picture { address, width, height },
            };
            let sizes = 1..=MOST;
            let good = sizes.contains(&picture.width) && sizes.contains(&picture.height);
            (good && (address != 0 || screen.is_some())).then_some(picture).ok_or(wrong)
        };
        let to = picture(to, to_width, to_height)?;
        let source = match what {
            FILL => None,
            COPY | BLEND => Some(picture(from, from_width, from_height)?),
            // Onto itself it would read what it has just drawn.
            STRETCH | STRETCH_BLEND if from != to.address => {
                Some(picture(from, from_width, from_height)?)
            }
            TRIANGLES if from == 0 => None,
            // From the picture that changes it would read what it has just drawn.
            TRIANGLES if from != to.address => Some(picture(from, from_width, from_height)?),
            SHAPE if from != 0 => Some(picture(from, from_width, from_height)?),
            _ => return Err(wrong),
        };
        // For triangles these say where they are, how many, and where the depths are.
        let (list, many, depth) = (from_x, from_y, rest);
        let three = what == TRIANGLES;
        let (from_x, from_y, rest) = if three { (0, 0, 0) } else { (from_x, from_y, rest) };
        if three && !(1..=triangles::COUNT).contains(&many) {
            return Err(wrong);
        }
        // Far more than a picture has, and far less than what could overflow.
        let near = -1 << 32..=1i64 << 32;
        let [x, y, from_x, from_y] = [x, y, from_x, from_y].map(|n| n as i64);
        let (width, height) = (width as i64, height as i64);
        let stretched = matches!(what, STRETCH | STRETCH_BLEND);
        let (part_width, part_height) = ((rest & 0xffff_ffff) as i64, (rest >> 32) as i64);
        let sizes = 1..=MOST as i64;
        if (if stretched { !sizes.contains(&part_width) || !sizes.contains(&part_height) } else { rest != 0 })
            || fields[14] > 255
            || ![x, y, from_x, from_y].iter().all(|n| near.contains(n))
            || !(0..=1 << 32).contains(&width)
            || !(0..=1 << 32).contains(&height)
        {
            return Err(wrong);
        }

        // The part that is on the picture.
        let (left, top) = (x.max(0), y.max(0));
        let count = (x + width).min(to.width as i64) - left;
        let lines = (y + height).min(to.height as i64) - top;
        if count <= 0 || lines <= 0 || strength == 0 {
            return Ok(());
        }
        let (count, lines) = (count as u64, lines as u64);
        if three {
            let (left, top) = (left as u64, top as u64);
            let part = Part { left, top, right: left + count, bottom: top + lines };
            let all = Triangles { list, count: many, to, depth, texture: source, part, dark: colour, strength };
            return self.draw_triangles(&all, rows, &mut screen);
        }
        // The source repeats in all directions.
        let place = |line: u64| {
            let from = source?;
            let x = (from_x + left - x).rem_euclid(from.width as i64) as u64;
            let y = (from_y + top - y + line as i64).rem_euclid(from.height as i64) as u64;
            Some((from, x, y))
        };
        let size = if what == SHAPE { 1 } else { 4 };
        // Where pixel `at` of `whole` comes from, in a part of `part` pixels: what lies under its middle.
        let under = |at: i64, whole: i64, part: i64| (2 * at + 1) * part / (2 * whole);
        // For a stretched one: the source's row, and the columns that are needed of it.
        let stretch = |line: u64| {
            let from = source.filter(|_| stretched)?;
            let (across, down) = (from.width as i64, from.height as i64);
            let y = (from_y + under(top - y + line as i64, height, part_height)).rem_euclid(down);
            let first = from_x + under(left - x, width, part_width);
            let last = from_x + under(left - x + count as i64 - 1, width, part_width);
            // If it goes over an edge, all of them.
            let inside = first.div_euclid(across) == last.div_euclid(across);
            let (begin, end) = if inside {
                (first.rem_euclid(across), last.rem_euclid(across) + 1)
            } else {
                (0, across)
            };
            Some((from, y as u64, begin as u64, end as u64))
        };

        // Rows of a narrow picture often share a page, which needs only one look.
        let page = |at: u64, len: u64| {
            let first = at / PAGE_SIZE;
            (first == at.wrapping_add(len - 1) / PAGE_SIZE).then_some(first)
        };
        let (mut written, mut read) = (None, None);
        for line in 0..lines {
            if to.address != 0 {
                let at = to.at(left as u64, top as u64 + line, 4);
                let whole = page(at, 4 * count);
                if whole.is_none() || whole != written {
                    self.check(at, 4 * count, Access::Write)?;
                    written = whole;
                }
            }
            if let Some((from, y, begin, end)) = stretch(line) {
                if from.address != 0 {
                    let (at, len) = (from.at(begin, y, 4), 4 * (end - begin));
                    let whole = page(at, len);
                    if whole.is_none() || whole != read {
                        self.check(at, len, Access::Read)?;
                        read = whole;
                    }
                }
            } else if let Some((from, x, y)) = place(line).filter(|p| p.0.address != 0) {
                if x + count <= from.width {
                    self.check(from.at(x, y, size), size * count, Access::Read)?;
                } else {
                    self.check(from.at(0, y, size), size * from.width, Access::Read)?;
                }
            }
        }

        let whole = strength == 255 && matches!(what, FILL | COPY | STRETCH);
        // Moving a part of a picture down over itself has to begin at the bottom.
        let upward = source == Some(to) && from_y < y;
        let count = count as usize;
        let [old, new, wide] = rows;
        let mut held = None;
        let (old, new) = (&mut old[..count], &mut new[..count]);
        if source.is_none() {
            new.fill(colour);
        }
        for line in 0..lines {
            let line = if upward { lines - 1 - line } else { line };
            if let Some((from, row, begin, end)) = stretch(line) {
                // Rows that are stretched down come from the same one many times.
                if held != Some(row) {
                    held = Some(row);
                    let part = &mut wide[..(end - begin) as usize];
                    match &screen {
                        Some(screen) if from.address == 0 => {
                            let at = (row * from.width + begin) as usize;
                            part.copy_from_slice(&screen.pixels[at..at + part.len()]);
                        }
                        _ => self.load_pixels(from.at(begin, row, 4), part)?,
                    }
                    for (i, pixel) in new.iter_mut().enumerate() {
                        let at = from_x + under(left - x + i as i64, width, part_width);
                        *pixel = wide[(at.rem_euclid(from.width as i64) as u64 - begin) as usize];
                    }
                }
            } else if let Some((from, mut x, y)) = place(line) {
                let mut filled = 0;
                while filled < count {
                    let some = (from.width - x).min((count - filled) as u64) as usize;
                    let part = &mut new[filled..filled + some];
                    match &screen {
                        Some(screen) if from.address == 0 => {
                            let at = (y * from.width + x) as usize;
                            part.copy_from_slice(&screen.pixels[at..at + some]);
                        }
                        _ if what == SHAPE => self.load_shape(from.at(x, y, 1), part)?,
                        _ => self.load_pixels(from.at(x, y, 4), part)?,
                    }
                    filled += some;
                    x = 0;
                }
            }
            let y = top as u64 + line;
            let at = (y * to.width + left as u64) as usize;
            let mut seen = match &mut screen {
                Some(screen) if to.address == 0 => Some(&mut screen.pixels[at..at + count]),
                _ => None,
            };
            let at = to.at(left as u64, y, 4);
            if whole {
                match seen {
                    Some(seen) => seen.copy_from_slice(new),
                    None => self.store_pixels(at, new)?,
                }
                continue;
            }
            match &seen {
                Some(seen) => old.copy_from_slice(seen),
                None => self.load_pixels(at, old)?,
            }
            let pixels = old.iter_mut().zip(new.iter());
            match what {
                FILL | COPY | STRETCH => pixels.for_each(|(old, new)| *old = mix(*old, *new, strength)),
                BLEND | STRETCH_BLEND => pixels.for_each(|(old, new)| {
                    *old = mix(*old, *new | 0xff00_0000, part(*new >> 24, strength))
                }),
                _ => pixels.for_each(|(old, new)| *old = mix(*old, colour, part(*new, strength))),
            }
            match &mut seen {
                Some(seen) => seen.copy_from_slice(old),
                None => self.store_pixels(at, old)?,
            }
        }
        Ok(())
    }

    /// Whether the program may use all of these bytes.
    pub(crate) fn check(&mut self, at: u64, len: u64, access: Access) -> Result<(), Trap> {
        let mut done = 0;
        while done < len {
            let va = at.wrapping_add(done);
            self.place(va, access)?;
            done += PAGE_SIZE - va % PAGE_SIZE;
        }
        Ok(())
    }

    pub(crate) fn load_pixels(&mut self, at: u64, pixels: &mut [u32]) -> Result<(), Trap> {
        if let [pixel] = pixels {
            *pixel = self.load(at, 4)? as u32;
            return Ok(());
        }
        let mut bytes = [0; 1024];
        for (i, pixels) in pixels.chunks_mut(256).enumerate() {
            let bytes = &mut bytes[..4 * pixels.len()];
            self.load_bytes(at.wrapping_add(1024 * i as u64), bytes)?;
            for (pixel, bytes) in pixels.iter_mut().zip(bytes.chunks_exact(4)) {
                *pixel = u32::from_le_bytes(bytes.try_into().unwrap());
            }
        }
        Ok(())
    }

    pub(crate) fn store_pixels(&mut self, at: u64, pixels: &[u32]) -> Result<(), Trap> {
        if let [pixel] = pixels {
            return self.store(at, 4, (*pixel).into());
        }
        let mut bytes = [0; 1024];
        for (i, pixels) in pixels.chunks(256).enumerate() {
            let bytes = &mut bytes[..4 * pixels.len()];
            for (pixel, bytes) in pixels.iter().zip(bytes.chunks_exact_mut(4)) {
                bytes.copy_from_slice(&pixel.to_le_bytes());
            }
            self.store_bytes(at.wrapping_add(1024 * i as u64), bytes)?;
        }
        Ok(())
    }

    /// A shape has a byte for each pixel.
    fn load_shape(&mut self, at: u64, pixels: &mut [u32]) -> Result<(), Trap> {
        let mut bytes = [0; 1024];
        for (i, pixels) in pixels.chunks_mut(1024).enumerate() {
            let bytes = &mut bytes[..pixels.len()];
            self.load_bytes(at.wrapping_add(1024 * i as u64), bytes)?;
            for (pixel, byte) in pixels.iter_mut().zip(bytes) {
                *pixel = u32::from(*byte);
            }
        }
        Ok(())
    }
}

