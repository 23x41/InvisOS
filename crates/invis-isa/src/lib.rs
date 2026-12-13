//! The InvisOS instruction set, shared by the assembler and the VM.
//!
//! The opcode table is generated from `opcodes.yaml`. The encoding is described in
//! `docs/ISA.md`. This crate does not depend on an operating system.
#![no_std]

include!(concat!(env!("OUT_DIR"), "/opcodes.rs"));

/// Characters in a group.
pub const GROUP_LENGTH: usize = 4;
/// The group `CCCC`: the extension prefix before an opcode, the end marker in a number.
pub const LAST_GROUP: u8 = 80;
/// Digit groups count in base 27.
pub const DIGIT_BASE: u64 = 27;
/// Digit groups in the longest number.
pub const MAX_DIGITS: usize = 14;
/// Digit groups in every label.
pub const LABEL_DIGITS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    Reg,
    Num,
    Label,
}

#[derive(Debug)]
pub struct Opcode {
    pub code: u8,
    pub mnemonic: &'static str,
    pub operands: &'static [Operand],
    pub privileged: bool,
}

pub fn opcode(code: u8) -> Option<&'static Opcode> {
    OPCODES.iter().find(|op| op.code == code)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The invisible characters do not divide into whole groups.
    PartialGroup,
    /// The program does not fit in memory.
    TooLarge,
}

/// Decodes invisible text to one byte per group and returns the number of groups.
/// All other characters are ignored.
pub fn load(text: &str, memory: &mut [u8]) -> Result<usize, LoadError> {
    let (mut groups, mut digits, mut value) = (0, 0, 0);
    for c in text.chars() {
        let Some(digit) = ALPHABET.iter().position(|&a| a == c) else {
            continue;
        };
        value = value * 3 + digit as u8;
        digits += 1;
        if digits == GROUP_LENGTH {
            *memory.get_mut(groups).ok_or(LoadError::TooLarge)? = value;
            groups += 1;
            (digits, value) = (0, 0);
        }
    }
    if digits == 0 { Ok(groups) } else { Err(LoadError::PartialGroup) }
}

/// The four characters of a group.
pub fn group_chars(group: u8) -> [char; GROUP_LENGTH] {
    assert!(group <= LAST_GROUP);
    [27, 9, 3, 1].map(|place| ALPHABET[(group / place % 3) as usize])
}

/// Writes an opcode as one or two groups.
pub fn encode_opcode(code: u8, mut put: impl FnMut(u8)) {
    if code >= LAST_GROUP {
        put(LAST_GROUP);
    }
    put(code % LAST_GROUP);
}

/// Writes a number, most significant digit first, padded with zero digits to at
/// least `min_digits`, then the end marker.
pub fn encode_number(value: u64, min_digits: usize, mut put: impl FnMut(u8)) {
    let (mut digits, mut rest, mut count) = ([0; MAX_DIGITS], value, 0);
    while rest > 0 {
        digits[count] = (rest % DIGIT_BASE) as u8;
        rest /= DIGIT_BASE;
        count += 1;
    }
    for &digit in digits[..count.max(min_digits)].iter().rev() {
        put(digit);
    }
    put(LAST_GROUP);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Not a valid instruction.
    Illegal,
    /// The instruction runs past the end of memory.
    OutOfBounds,
}

#[derive(Debug)]
pub struct Instruction {
    pub opcode: &'static Opcode,
    /// Register numbers, numbers and addresses, in operand order.
    pub args: [u64; 4],
    /// Length in groups.
    pub len: usize,
}

/// Decodes the instruction at the start of `memory`.
pub fn decode(memory: &[u8]) -> Result<Instruction, DecodeError> {
    let mut len = 0;
    let mut next = || {
        let group = *memory.get(len).ok_or(DecodeError::OutOfBounds)?;
        len += 1;
        Ok(group)
    };
    let mut code = next()?;
    if code == LAST_GROUP {
        code = next()?;
        if code >= LAST_GROUP {
            return Err(DecodeError::Illegal);
        }
        code += LAST_GROUP;
    } else if code > LAST_GROUP {
        return Err(DecodeError::Illegal);
    }
    let opcode = opcode(code).ok_or(DecodeError::Illegal)?;
    let mut args = [0; 4];
    for (arg, kind) in args.iter_mut().zip(opcode.operands) {
        *arg = match kind {
            Operand::Reg => match next()? {
                r @ 0..32 => r.into(),
                _ => return Err(DecodeError::Illegal),
            },
            Operand::Num => decode_number(&mut next)?,
            Operand::Label => decode_number(&mut next)?,
        };
    }
    Ok(Instruction { opcode, args, len })
}

fn decode_number(next: &mut impl FnMut() -> Result<u8, DecodeError>) -> Result<u64, DecodeError> {
    let mut value: u64 = 0;
    for _ in 0..=MAX_DIGITS {
        let group = next()?;
        if group == LAST_GROUP {
            return Ok(value);
        }
        if u64::from(group) >= DIGIT_BASE {
            return Err(DecodeError::Illegal);
        }
        value = value
            .checked_mul(DIGIT_BASE)
            .and_then(|v| v.checked_add(group.into()))
            .ok_or(DecodeError::Illegal)?;
    }
    Err(DecodeError::Illegal)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::{string::String, vec::Vec};

    #[test]
    fn groups_round_trip() {
        let text: String = (0..=LAST_GROUP).flat_map(group_chars).collect();
        let mut memory = [0; 81];
        assert_eq!(load(&text, &mut memory), Ok(81));
        assert!(memory.iter().enumerate().all(|(i, &g)| i == g as usize));
        assert_eq!(load(&text, &mut memory[..80]), Err(LoadError::TooLarge));
        let cut = &text[..text.len() - ALPHABET[2].len_utf8()];
        assert_eq!(load(cut, &mut memory), Err(LoadError::PartialGroup));
    }

    #[test]
    fn other_characters_are_ignored() {
        let text: String = group_chars(50).iter().flat_map(|&c| ['x', c, '\n']).collect();
        let mut memory = [0; 1];
        assert_eq!(load(&text, &mut memory), Ok(1));
        assert_eq!(memory, [50]);
    }

    #[test]
    fn numbers_round_trip() {
        for value in [0, 1, 26, 27, 255, 1 << 48, u64::MAX] {
            for min in [0, LABEL_DIGITS] {
                let mut groups = Vec::new();
                encode_number(value, min, |g| groups.push(g));
                let mut it = groups.iter().copied();
                let mut next = || it.next().ok_or(DecodeError::OutOfBounds);
                assert_eq!(decode_number(&mut next), Ok(value));
                assert!(it.next().is_none());
            }
        }
    }

    #[test]
    fn bad_instructions_are_rejected() {
        for bad in [&[0][..], &[80, 80], &[81], &[op::PUSH, 32], &[op::LIT, 0, 27]] {
            assert_eq!(decode(bad).unwrap_err(), DecodeError::Illegal);
        }
        let mut too_big = std::vec![op::LIT, 0];
        too_big.extend([26; 14]);
        too_big.push(80);
        assert_eq!(decode(&too_big).unwrap_err(), DecodeError::Illegal);
        assert_eq!(decode(&[op::LIT, 0, 1]).unwrap_err(), DecodeError::OutOfBounds);
    }
}
