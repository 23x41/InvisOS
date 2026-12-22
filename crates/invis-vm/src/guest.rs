//! Guests: other operating systems, each on a virtual PC of its own. A host that can run them
//! says so in device register GUESTS, and DMA_SETUP hands it a block of numbers that lies in a
//! program's memory. This file only carries the block and the bytes that belong to it to the
//! host and back; docs/ISA.md describes what they mean.

use crate::{Access, Devices, Trap, USER_RING, Vm, control, draw::WRONG};
use core::mem::replace;

/// Numbers in a block, 8 bytes each.
pub const FIELDS: usize = 64;
pub const BLOCK: usize = 8 * FIELDS;
/// The most bytes that go with a block, in either direction.
pub const DATA: usize = 4096;

pub type Fields = [u64; FIELDS];

/// Places in a block.
pub mod field {
    pub const WHAT: usize = 0;
    pub const GUEST: usize = 1;
    pub const BUFFER: usize = 2;
    pub const COUNT: usize = 3;
    pub const PLACE: usize = 4;
    pub const WIDTH: usize = 5;
    pub const HEIGHT: usize = 6;
    pub const ROW: usize = 7;
    pub const WHY: usize = 8;
    pub const PORT: usize = 9;
    pub const SIZE: usize = 10;
    pub const VALUE: usize = 11;
    pub const TIMES: usize = 12;
    pub const INTERRUPT: usize = 13;
    pub const WANTED: usize = 14;
    pub const OPEN: usize = 15;
    pub const NOW: usize = 16;
    pub const STOPS: usize = 17;
    /// The sixteen registers in the processor's own order: rax, rcx, rdx, rbx, rsp, rbp, rsi,
    /// rdi, r8 to r15.
    pub const REGISTERS: usize = 24;
    pub const RIP: usize = 40;
    pub const RFLAGS: usize = 41;
    /// Where the segments es, cs, ss and ds start.
    pub const SEGMENTS: usize = 42;
    pub const CR0: usize = 46;
}

/// What can be done.
pub mod what {
    pub const MAKE: u64 = 1;
    pub const RUN: u64 = 2;
    pub const READ: u64 = 3;
    pub const WRITE: u64 = 4;
    pub const END: u64 = 5;
    pub const SHOW: u64 = 6;
    pub const KEYS: u64 = 7;
    pub const SAY: u64 = 8;
    pub const LETTERS: u64 = 9;
}

/// Why RUN came back.
pub mod why {
    pub const TICK: u64 = 1;
    pub const READY: u64 = 2;
    pub const IN: u64 = 3;
    pub const OUT: u64 = 4;
    pub const BIOS: u64 = 5;
    pub const HALT: u64 = 6;
    pub const MEMORY: u64 = 7;
    pub const CRASH: u64 = 8;
    pub const UNKNOWN: u64 = 9;
}

impl Vm<'_> {
    /// Does what the block at `at` says. If that can't be done, the control registers say why,
    /// as for a drawing command.
    pub(crate) fn guest(&mut self, at: u64, len: u64, devices: &mut impl Devices) -> bool {
        let ring = replace(&mut self.ring, USER_RING);
        let result = self.guest_block(at, len, devices);
        self.ring = ring;
        self.steps = 1; // it may have taken long, so look at the clock at once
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

    fn guest_block(&mut self, at: u64, len: u64, devices: &mut impl Devices) -> Result<(), Trap> {
        let wrong = Trap::IllegalInstruction;
        if len != BLOCK as u64 {
            return Err(wrong);
        }
        let mut bytes = [0; BLOCK];
        self.load_bytes(at, &mut bytes)?;
        let mut fields = [0; FIELDS];
        for (field, bytes) in fields.iter_mut().zip(bytes.as_chunks().0) {
            *field = u64::from_le_bytes(*bytes);
        }
        let buffer = fields[field::BUFFER];
        // Nothing happens before it is sure that the answer has a place.
        self.may_store(at, BLOCK)?;
        self.may_store(buffer, DATA)?;
        let mut data = [0; DATA];
        let count = fields[field::COUNT] as usize;
        self.load_bytes(buffer, data.get_mut(..count).ok_or(wrong)?)?;
        if !devices.guest(&mut fields, &mut data) {
            return Err(wrong);
        }
        let count = fields[field::COUNT] as usize;
        self.store_bytes(buffer, data.get(..count).ok_or(wrong)?)?;
        for (field, bytes) in fields.iter().zip(bytes.as_chunks_mut().0) {
            *bytes = field.to_le_bytes();
        }
        self.store_bytes(at, &bytes)
    }

    fn may_store(&mut self, at: u64, len: usize) -> Result<(), Trap> {
        for byte in (0..len as u64).step_by(4096).chain([len as u64 - 1]) {
            self.place(at.wrapping_add(byte), Access::Write)?;
        }
        Ok(())
    }
}
