//! What makes the machine fast: where pages are, and instructions that are decoded already.
//! None of it shows. Whatever was made from some bytes of memory is forgotten when those
//! bytes change, so programs see memory, page tables and their own code as they are now.

use crate::{Access, KERNEL_RING, MEMORY_SIZE};
use invis_isa::{Instruction, KERNEL_BASE, PAGE_SIZE};

/// Pages remembered for each kind of access, and instructions.
const PLACES: usize = 256;
const INSTRUCTIONS: usize = 1 << 16;
/// Memory is marked in blocks of this many bytes.
const BLOCK: usize = 16;
/// Marks: an entry of a page table that a place came from, and code.
const TABLE: u8 = 1;
const CODE: u8 = 2;

/// A tag is the page's number, whether a user program asks, and the age of the cache.
const USER: u64 = 1 << 52;
const AGE: u64 = 1 << 53;

#[derive(Clone, Copy)]
struct Place {
    tag: u64,
    frame: usize,
}

pub(crate) struct Decoded {
    /// Its physical address + 1; 0 means nothing is here.
    tag: u32,
    pub code: u8,
    pub len: u8,
    pub privileged: bool,
    pub args: [u64; 4],
}

/// All zero bytes is a valid cache for [`crate::Vm::new`].
pub struct Cache {
    /// AGE times a number from 1, which grows to forget all places at once.
    age: u64,
    places: [[Place; PLACES]; 3],
    /// The last one is for what can't be kept.
    pub(crate) instructions: [Decoded; INSTRUCTIONS + 1],
    marks: [u8; MEMORY_SIZE / BLOCK],
}

impl Cache {
    pub(crate) fn clear(&mut self, memory: usize) {
        assert!(memory <= MEMORY_SIZE);
        self.age = 0;
        self.forget_places();
        self.places = [[Place { tag: 0, frame: 0 }; PLACES]; 3];
        self.instructions.iter_mut().for_each(|ins| ins.tag = 0);
        self.marks.fill(0);
    }

    pub(crate) fn forget_places(&mut self) {
        self.age = self.age.wrapping_add(AGE);
        if self.age == 0 {
            self.age = AGE;
            self.places.as_flattened_mut().iter_mut().for_each(|place| place.tag = 0);
        }
    }

    #[inline(always)]
    fn tag(&self, va: u64, ring: u64) -> u64 {
        va / PAGE_SIZE | if ring == KERNEL_RING { 0 } else { USER } | self.age
    }

    #[inline(always)]
    pub(crate) fn place(&self, va: u64, access: Access, ring: u64) -> Option<usize> {
        let place = &self.places[access as usize][(va / PAGE_SIZE) as usize % PLACES];
        (place.tag == self.tag(va, ring)).then_some(place.frame | (va % PAGE_SIZE) as usize)
    }

    pub(crate) fn remember_place(&mut self, va: u64, access: Access, ring: u64, frame: usize) {
        let tag = self.tag(va, ring);
        self.places[access as usize][(va / PAGE_SIZE) as usize % PLACES] = Place { tag, frame };
    }

    /// A place came from the page table entry at this physical address.
    pub(crate) fn mark_table(&mut self, at: usize) {
        self.marks[at / BLOCK] |= TABLE;
    }

    /// Where the instruction at a physical address is in `instructions`.
    #[inline(always)]
    pub(crate) fn find_instruction(&self, physical: usize) -> Option<usize> {
        let slot = physical % INSTRUCTIONS;
        (self.instructions[slot].tag == physical as u32 + 1).then_some(slot)
    }

    pub(crate) fn remember_instruction(&mut self, at: usize, ins: &Instruction, keep: bool) -> usize {
        let slot = if keep { at % INSTRUCTIONS } else { INSTRUCTIONS };
        if keep {
            self.marks[at / BLOCK..=(at + ins.len - 1) / BLOCK].iter_mut().for_each(|m| *m |= CODE);
        }
        self.instructions[slot] = Decoded {
            tag: at as u32 + 1,
            code: ins.opcode.code,
            len: ins.len as u8,
            privileged: ins.opcode.privileged,
            args: ins.args,
        };
        slot
    }

    /// These bytes of memory changed, at least one.
    #[inline(always)]
    pub(crate) fn changed(&mut self, physical: usize, len: usize) {
        let (first, last) = (physical / BLOCK, (physical + len - 1) / BLOCK);
        if len <= BLOCK {
            if self.marks[first] | self.marks[last] == 0 {
                return;
            }
        } else if self.marks[first..=last].iter().all(|&mark| mark == 0) {
            return;
        }
        self.forget(first, last);
    }

    #[cold]
    #[inline(never)]
    fn forget(&mut self, first: usize, last: usize) {
        for block in first..=last {
            let mark = core::mem::take(&mut self.marks[block]);
            if mark & TABLE != 0 {
                self.forget_places();
            }
            if mark & CODE != 0 {
                // Also those that start before the block and reach it
                let start = (block * BLOCK).saturating_sub(crate::MAX_INSTRUCTION);
                for physical in start..(block + 1) * BLOCK {
                    let ins = &mut self.instructions[physical % INSTRUCTIONS];
                    if ins.tag == physical as u32 + 1 {
                        ins.tag = 0;
                    }
                }
            }
        }
    }
}

const _: () = assert!(KERNEL_BASE / PAGE_SIZE < USER);
