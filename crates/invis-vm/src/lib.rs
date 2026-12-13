//! The InvisOS virtual machine core: decode, execute, memory and traps.
//!
//! It does not depend on an operating system; devices are reached through
//! [`Devices`]. Instruction behaviour is described in `docs/ISA.md`.
#![no_std]

use core::fmt;
use invis_isa::{DecodeError, decode, op};

/// Bytes of memory the host tools give a program.
pub const MEMORY_SIZE: usize = 16 * 1024 * 1024;

pub const ZERO: u64 = 1;
pub const CARRY: u64 = 2;
pub const SIGN: u64 = 4;
pub const OVERFLOW: u64 = 8;

/// Device registers, used by IN and OUT. `None` means there is no such register.
pub trait Devices {
    fn read(&mut self, register: u64) -> Option<u64>;
    fn write(&mut self, register: u64, value: u64) -> Option<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap {
    IllegalInstruction,
    DivideByZero,
    /// The BREAK instruction.
    Breakpoint,
    /// Access outside memory, at this address.
    MemoryFault(u64),
    DeviceFault(u64),
    /// A valid opcode that this VM does not support yet.
    Unimplemented(&'static str),
}

impl fmt::Display for Trap {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Trap::IllegalInstruction => write!(f, "illegal instruction"),
            Trap::DivideByZero => write!(f, "division by zero"),
            Trap::Breakpoint => write!(f, "breakpoint"),
            Trap::MemoryFault(at) => write!(f, "memory fault at address {at:#x}"),
            Trap::DeviceFault(register) => write!(f, "no device register {register:#x}"),
            Trap::Unimplemented(name) => write!(f, "{name} is not implemented yet"),
        }
    }
}

pub struct Vm<'m> {
    pub registers: [u64; 32],
    pub sp: u64,
    pub pc: u64,
    pub flags: u64,
    pub memory: &'m mut [u8],
}

impl<'m> Vm<'m> {
    /// Starts at address 0 with the stack at the top of memory.
    pub fn new(memory: &'m mut [u8]) -> Self {
        Vm { registers: [0; 32], sp: memory.len() as u64, pc: 0, flags: 0, memory }
    }

    /// Puts everything but memory back to its starting state.
    pub fn reset(&mut self, entry: u64) {
        self.registers = [0; 32];
        self.sp = self.memory.len() as u64;
        self.pc = entry;
        self.flags = 0;
    }

    /// Runs until HALT and returns its status. On a trap, `pc` is the instruction
    /// that caused it.
    pub fn run(&mut self, devices: &mut impl Devices) -> Result<u64, Trap> {
        loop {
            if let Some(status) = self.step(devices)? {
                return Ok(status);
            }
        }
    }

    fn slice(&mut self, at: u64, len: usize) -> Result<&mut [u8], Trap> {
        usize::try_from(at)
            .ok()
            .and_then(|start| self.memory.get_mut(start..start.checked_add(len)?))
            .ok_or(Trap::MemoryFault(at))
    }

    fn load(&mut self, at: u64, len: usize) -> Result<u64, Trap> {
        let mut bytes = [0; 8];
        bytes[..len].copy_from_slice(self.slice(at, len)?);
        Ok(u64::from_le_bytes(bytes))
    }

    fn store(&mut self, at: u64, len: usize, value: u64) -> Result<(), Trap> {
        self.slice(at, len)?.copy_from_slice(&value.to_le_bytes()[..len]);
        Ok(())
    }

    fn push(&mut self, value: u64) -> Result<(), Trap> {
        let sp = self.sp.wrapping_sub(8);
        self.store(sp, 8, value)?;
        self.sp = sp;
        Ok(())
    }

    fn pop(&mut self) -> Result<u64, Trap> {
        let value = self.load(self.sp, 8)?;
        self.sp += 8;
        Ok(value)
    }

    fn flag(&self, flag: u64) -> bool {
        self.flags & flag != 0
    }

    fn set_flags(&mut self, result: u64, carry: bool, overflow: bool) {
        self.flags = u64::from(result == 0) * ZERO
            | u64::from(carry) * CARRY
            | u64::from((result as i64) < 0) * SIGN
            | u64::from(overflow) * OVERFLOW;
    }

    fn add(&mut self, a: u64, b: u64, carry: bool) -> u64 {
        let (sum, c1) = a.overflowing_add(b);
        let (sum, c2) = sum.overflowing_add(carry.into());
        self.set_flags(sum, c1 || c2, ((a ^ sum) & (b ^ sum)) >> 63 != 0);
        sum
    }

    fn sub(&mut self, a: u64, b: u64, borrow: bool) -> u64 {
        let (diff, b1) = a.overflowing_sub(b);
        let (diff, b2) = diff.overflowing_sub(borrow.into());
        self.set_flags(diff, b1 || b2, ((a ^ b) & (a ^ diff)) >> 63 != 0);
        diff
    }

    fn logic(&mut self, result: u64) -> u64 {
        self.set_flags(result, false, false);
        result
    }

    /// Runs one instruction. Returns the status if it was HALT.
    pub fn step(&mut self, devices: &mut impl Devices) -> Result<Option<u64>, Trap> {
        let start = usize::try_from(self.pc).ok().and_then(|pc| self.memory.get(pc..));
        let ins = decode(start.ok_or(Trap::MemoryFault(self.pc))?).map_err(|e| match e {
            DecodeError::Illegal => Trap::IllegalInstruction,
            DecodeError::OutOfBounds => Trap::MemoryFault(self.memory.len() as u64),
        })?;
        let mut next = self.pc + ins.len as u64;

        // `a`, `b` and `c` are the raw operands. `r!(x)` is the register named by x.
        let [a, b, c, _] = ins.args;
        macro_rules! r {
            ($x:expr) => {
                self.registers[$x as usize]
            };
        }
        let carry = self.flag(CARRY);
        let zero = self.flag(ZERO);
        let less = self.flag(SIGN) != self.flag(OVERFLOW);
        let mut jump_if = |condition: bool, target: u64| {
            if condition {
                next = target;
            }
        };

        match ins.opcode.code {
            op::MOV => r!(a) = r!(b),
            op::LIT | op::LEA => r!(a) = b,
            op::LOAD8 => r!(a) = self.load(r!(b).wrapping_add(c), 1)?,
            op::LOAD16 => r!(a) = self.load(r!(b).wrapping_add(c), 2)?,
            op::LOAD32 => r!(a) = self.load(r!(b).wrapping_add(c), 4)?,
            op::LOAD64 => r!(a) = self.load(r!(b).wrapping_add(c), 8)?,
            op::STORE8 => self.store(r!(a).wrapping_add(b), 1, r!(c))?,
            op::STORE16 => self.store(r!(a).wrapping_add(b), 2, r!(c))?,
            op::STORE32 => self.store(r!(a).wrapping_add(b), 4, r!(c))?,
            op::STORE64 => self.store(r!(a).wrapping_add(b), 8, r!(c))?,
            op::PUSH => self.push(r!(a))?,
            op::POP => r!(a) = self.pop()?,
            op::CLEAR => r!(a) = 0,
            op::XCHG => self.registers.swap(a as usize, b as usize),
            op::SEXT8 => r!(a) = r!(b) as i8 as u64,
            op::SEXT16 => r!(a) = r!(b) as i16 as u64,
            op::SEXT32 => r!(a) = r!(b) as i32 as u64,
            op::ZEXT8 => r!(a) = r!(b) as u8 as u64,
            op::ZEXT16 => r!(a) = r!(b) as u16 as u64,
            op::ZEXT32 => r!(a) = r!(b) as u32 as u64,
            op::GETSP => r!(a) = self.sp,
            op::SETSP => self.sp = r!(a),
            op::GETFLAGS => r!(a) = self.flags,
            op::SETFLAGS => self.flags = r!(a) & (ZERO | CARRY | SIGN | OVERFLOW),

            op::ADD => r!(a) = self.add(r!(b), r!(c), false),
            op::ADDI => r!(a) = self.add(r!(b), c, false),
            op::SUB => r!(a) = self.sub(r!(b), r!(c), false),
            op::ADC => r!(a) = self.add(r!(b), r!(c), carry),
            op::SBB => r!(a) = self.sub(r!(b), r!(c), carry),
            op::MUL => r!(a) = r!(b).wrapping_mul(r!(c)),
            op::MULHU => r!(a) = ((r!(b) as u128 * r!(c) as u128) >> 64) as u64,
            op::MULHS => {
                r!(a) = ((r!(b) as i64 as i128 * r!(c) as i64 as i128) >> 64) as u64;
            }
            op::DIVU => r!(a) = r!(b).checked_div(r!(c)).ok_or(Trap::DivideByZero)?,
            op::MODU => r!(a) = r!(b).checked_rem(r!(c)).ok_or(Trap::DivideByZero)?,
            op::DIVS | op::MODS if r!(c) == 0 => return Err(Trap::DivideByZero),
            op::DIVS => r!(a) = (r!(b) as i64).wrapping_div(r!(c) as i64) as u64,
            op::MODS => r!(a) = (r!(b) as i64).wrapping_rem(r!(c) as i64) as u64,
            op::NEG => r!(a) = self.sub(0, r!(b), false),
            op::INC => {
                r!(a) = self.add(r!(a), 1, false);
                self.flags = self.flags & !CARRY | u64::from(carry) * CARRY;
            }
            op::DEC => {
                r!(a) = self.sub(r!(a), 1, false);
                self.flags = self.flags & !CARRY | u64::from(carry) * CARRY;
            }
            op::AND => r!(a) = self.logic(r!(b) & r!(c)),
            op::OR => r!(a) = self.logic(r!(b) | r!(c)),
            op::XOR => r!(a) = self.logic(r!(b) ^ r!(c)),
            op::TEST => _ = self.logic(r!(a) & r!(b)),
            op::NOT => r!(a) = !r!(b),
            op::SHL => r!(a) = r!(b).wrapping_shl(r!(c) as u32),
            op::SHR => r!(a) = r!(b).wrapping_shr(r!(c) as u32),
            op::SAR => r!(a) = (r!(b) as i64).wrapping_shr(r!(c) as u32) as u64,
            op::ROL => r!(a) = r!(b).rotate_left(r!(c) as u32 % 64),
            op::ROR => r!(a) = r!(b).rotate_right(r!(c) as u32 % 64),
            op::CMP => _ = self.sub(r!(a), r!(b), false),
            op::CMPI => _ = self.sub(r!(a), b, false),
            op::POPCNT => r!(a) = r!(b).count_ones().into(),
            op::CLZ => r!(a) = r!(b).leading_zeros().into(),
            op::CTZ => r!(a) = r!(b).trailing_zeros().into(),
            op::BSWAP => r!(a) = r!(b).swap_bytes(),

            op::NOP | op::FENCE => {}
            op::JMP => jump_if(true, a),
            op::JMPR => jump_if(true, r!(a)),
            op::JZ => jump_if(zero, a),
            op::JNZ => jump_if(!zero, a),
            op::JC => jump_if(carry, a),
            op::JNC => jump_if(!carry, a),
            op::JA => jump_if(!carry && !zero, a),
            op::JBE => jump_if(carry || zero, a),
            op::JL => jump_if(less, a),
            op::JGE => jump_if(!less, a),
            op::JG => jump_if(!less && !zero, a),
            op::JLE => jump_if(less || zero, a),
            op::JO => jump_if(self.flag(OVERFLOW), a),
            op::JNO => jump_if(!self.flag(OVERFLOW), a),
            op::LOOP => {
                r!(a) = r!(a).wrapping_sub(1);
                jump_if(r!(a) != 0, b);
            }
            op::CALL => {
                self.push(next)?;
                next = a;
            }
            op::CALLR => {
                self.push(next)?;
                next = r!(a);
            }
            op::RET => next = self.pop()?,

            op::CMOVZ if zero => r!(a) = r!(b),
            op::CMOVNZ if !zero => r!(a) = r!(b),
            op::CMOVC if carry => r!(a) = r!(b),
            op::CMOVNC if !carry => r!(a) = r!(b),
            op::CMOVL if less => r!(a) = r!(b),
            op::CMOVGE if !less => r!(a) = r!(b),
            op::CMOVZ | op::CMOVNZ | op::CMOVC | op::CMOVNC | op::CMOVL | op::CMOVGE => {}
            code @ (op::ATOMIC_XCHG | op::ATOMIC_ADD | op::ATOMIC_AND | op::ATOMIC_OR) => {
                let (at, value) = (r!(b), r!(c));
                let old = self.load(at, 8)?;
                let new = match code {
                    op::ATOMIC_XCHG => value,
                    op::ATOMIC_ADD => old.wrapping_add(value),
                    op::ATOMIC_AND => old & value,
                    _ => old | value,
                };
                self.store(at, 8, new)?;
                r!(a) = old;
            }
            op::ATOMIC_CAS => {
                let (expected, at, new) = (r!(a), r!(b), r!(c));
                let old = self.load(at, 8)?;
                if old == expected {
                    self.store(at, 8, new)?;
                }
                r!(a) = old;
                self.sub(old, expected, false);
            }

            op::IN => r!(a) = devices.read(r!(b)).ok_or(Trap::DeviceFault(r!(b)))?,
            op::OUT => devices.write(r!(a), r!(b)).ok_or(Trap::DeviceFault(r!(a)))?,
            op::BREAK => return Err(Trap::Breakpoint),
            op::HALT => return Ok(Some(r!(a))),
            _ => return Err(Trap::Unimplemented(ins.opcode.mnemonic)),
        }
        self.pc = next;
        Ok(None)
    }
}
