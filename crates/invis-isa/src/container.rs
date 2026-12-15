//! Objects and images: a header with a length and checksum around a body.
//!
//! Both start with group 0. That opcode is never assigned, so no working program
//! starts the same way. The bodies are described in `docs/ISA.md`.

use crate::{KERNEL_BASE, LoadError, Reader, encode_number, load};
use core::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Image = 1,
    Object = 2,
}

/// 64-bit FNV-1a over the kind and then the body, one group at a time.
fn checksum(kind: Kind, body: &[u8]) -> u64 {
    [kind as u8].iter().chain(body).fold(0xcbf2_9ce4_8422_2325, |hash, &group| {
        (hash ^ u64::from(group)).wrapping_mul(0x100_0000_01b3)
    })
}

pub fn encode_container(kind: Kind, body: &[u8], mut put: impl FnMut(u8)) {
    put(0);
    put(kind as u8);
    encode_number(body.len() as u64, 0, &mut put);
    encode_number(checksum(kind, body), 0, &mut put);
    body.iter().for_each(|&group| put(group));
}

/// Checks the header and returns the kind and where the body is, or `None` if these
/// groups are a plain program.
pub fn parse_container(groups: &[u8]) -> Result<Option<(Kind, Range<usize>)>, LoadError> {
    if groups.first() != Some(&0) {
        return Ok(None);
    }
    let mut reader = Reader::new(&groups[1..]);
    let kind = match reader.group() {
        Ok(1) => Kind::Image,
        Ok(2) => Kind::Object,
        _ => return Err(LoadError::BadHeader),
    };
    let len = reader.number().map_err(|_| LoadError::BadHeader)?;
    let sum = reader.number().map_err(|_| LoadError::BadHeader)?;
    let body = 1 + reader.at..groups.len();
    if body.len() as u64 != len {
        Err(LoadError::WrongLength)
    } else if checksum(kind, &groups[body.clone()]) != sum {
        Err(LoadError::BadChecksum)
    } else {
        Ok(Some((kind, body)))
    }
}

/// Where code linked at `base` lies in physical memory: user addresses as they are,
/// kernel addresses through the kernel window.
pub fn physical(base: u64) -> u64 {
    if base >= KERNEL_BASE { base - KERNEL_BASE } else { base }
}

/// A program in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loaded {
    /// The address of its first instruction.
    pub entry: u64,
    /// The physical address just after its last group.
    pub end: usize,
}

/// Loads a plain program at address 0, or a linked image at its base, into cleared
/// memory.
pub fn load_program(text: &str, memory: &mut [u8]) -> Result<Loaded, LoadError> {
    let len = load(text, memory)?;
    let body = match parse_container(&memory[..len])? {
        None => return Ok(Loaded { entry: 0, end: len }),
        Some((Kind::Object, _)) => return Err(LoadError::NotLinked),
        Some((Kind::Image, body)) => body,
    };
    let mut reader = Reader::new(&memory[body.clone()]);
    let base = reader.number().map_err(|_| LoadError::BadHeader)?;
    let entry = reader.number().map_err(|_| LoadError::BadHeader)?;
    let code = body.start + reader.at..len;
    let code_len = code.len() as u64;
    if base >= 1 << 48 || entry.wrapping_sub(base) >= code_len {
        return Err(LoadError::BadHeader);
    }
    let start = physical(base);
    let end = start.checked_add(code_len).filter(|&end| end <= memory.len() as u64);
    let end = end.ok_or(LoadError::TooLarge)? as usize;
    let start = start as usize;
    memory.copy_within(code, start);
    memory[..start].fill(0);
    memory[end..].fill(0);
    Ok(Loaded { entry, end })
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::group_chars;
    use std::{string::String, vec::Vec};

    fn container(kind: Kind, body: &[u8]) -> Vec<u8> {
        let mut groups = Vec::new();
        encode_container(kind, body, |g| groups.push(g));
        groups
    }

    fn text(groups: &[u8]) -> String {
        groups.iter().flat_map(|&g| group_chars(g)).collect()
    }

    #[test]
    fn images_load_at_their_base() {
        // Base 0, entry point 2, then four groups of code.
        let image = container(Kind::Image, &[80, 2, 80, 9, 8, 7, 6]);
        let mut memory = [0; 64];
        assert_eq!(load_program(&text(&image), &mut memory), Ok(Loaded { entry: 2, end: 4 }));
        assert_eq!(memory[..4], [9, 8, 7, 6]);
        assert!(memory[4..].iter().all(|&g| g == 0));

        // Base 30 in the kernel window, which is physical address 30.
        let mut body = Vec::new();
        encode_number(KERNEL_BASE + 30, 0, |g| body.push(g));
        encode_number(KERNEL_BASE + 31, 0, |g| body.push(g));
        body.extend([9, 8]);
        let image = container(Kind::Image, &body);
        let loaded = load_program(&text(&image), &mut memory);
        assert_eq!(loaded, Ok(Loaded { entry: KERNEL_BASE + 31, end: 32 }));
        assert_eq!(memory[30..32], [9, 8]);
        assert!(memory.iter().enumerate().all(|(i, &g)| (30..32).contains(&i) || g == 0));
        let image = container(Kind::Image, &[2, 10, 80, 2, 10, 80, 9]);
        assert_eq!(load_program(&text(&image), &mut memory), Err(LoadError::TooLarge));
    }

    #[test]
    fn damage_is_detected() {
        let image = container(Kind::Image, &[80, 2, 80, 9, 8, 7, 6]);
        for at in 0..image.len() {
            for change in 1..81 {
                let mut bad = image.clone();
                bad[at] = (bad[at] + change) % 81;
                // Changing the first group makes it a plain program instead.
                assert!(at == 0 || parse_container(&bad).is_err(), "{at} {change}");
            }
            assert!(at == 0 || parse_container(&image[..at]).is_err());
        }
        let mut longer = image.clone();
        longer.push(0);
        assert_eq!(parse_container(&longer), Err(LoadError::WrongLength));
    }

    #[test]
    fn only_linked_programs_load() {
        let mut memory = [0; 64];
        let object = text(&container(Kind::Object, &[80]));
        assert_eq!(load_program(&object, &mut memory), Err(LoadError::NotLinked));
        let outside = text(&container(Kind::Image, &[80, 1, 80, 9]));
        assert_eq!(load_program(&outside, &mut memory), Err(LoadError::BadHeader));
    }
}
