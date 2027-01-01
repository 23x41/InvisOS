//! Intel's 82540EM network card, which VirtualBox gives a machine unless told otherwise.

use crate::cpu::{out32, pci, pci_find};
use core::ptr::addr_of_mut;
use core::sync::atomic::{Ordering, fence};
use invis_vm::FRAME_SIZE;

const CONTROL: usize = 0;
const STATUS: usize = 0x08;
const INTERRUPTS_OFF: usize = 0xd8;
const RECEIVE: usize = 0x100;
const SEND: usize = 0x400;
const SEND_GAP: usize = 0x410;
const RECEIVE_RING: usize = 0x2800;
const SEND_RING: usize = 0x3800;
const MULTICAST: usize = 0x5200;
const ADDRESS: usize = 0x5400;
/// How many addresses the card can listen to, 8 bytes each.
const ADDRESSES: usize = 16;
/// In a ring's registers: its length, the card's place in it, and ours.
const LENGTH: usize = 0x08;
const HEAD: usize = 0x10;
const TAIL: usize = 0x18;

/// In STATUS: the cable is in.
const LINK: u32 = 1 << 1;

/// On, frames for several machines too, as IPv6 needs them, and broadcasts; no checksums at the end.
const RECEIVE_ON: u32 = 1 << 1 | 1 << 4 | 1 << 15 | 1 << 26;
/// On, short frames made longer, and the usual limits for collisions.
const SEND_ON: u32 = 1 << 1 | 1 << 3 | 0x10 << 4 | 0x40 << 12;

const RECEIVED: usize = 64;
const SENT: usize = 16;
const BUFFER: usize = 2048;
const DONE: u64 = 1 << 32;

/// What the card and we both look at. A ring's entry is an address, then the length, flags
/// and state in 8 bytes.
#[repr(C, align(16))]
struct Shared {
    receive: [[u64; 2]; RECEIVED],
    send: [[u64; 2]; SENT],
    received: [[u8; BUFFER]; RECEIVED],
    sent: [[u8; BUFFER]; SENT],
}

static mut SHARED: Shared = Shared {
    receive: [[0; 2]; RECEIVED],
    send: [[0; 2]; SENT],
    received: [[0; BUFFER]; RECEIVED],
    sent: [[0; BUFFER]; SENT],
};

pub struct Card {
    registers: usize,
    shared: *mut Shared,
    pub address: u64,
    pub on: bool,
    next_received: usize,
    next_sent: usize,
}

impl Card {
    pub fn find() -> Option<Card> {
        let device = pci_find(0x100e_8086)?;
        let command = pci(device, 4);
        out32(0xcf8, 1 << 31 | device << 11 | 4);
        out32(0xcfc, command & 0xffff | 6); // its registers, and its way to memory
        let registers = (pci(device, 0x10) & !15) as usize;
        let shared = addr_of_mut!(SHARED);
        let mut card = Card { registers, shared, address: 0, on: false, next_received: 0, next_sent: 0 };
        // It comes fresh from the PC's own reset.
        card.set(INTERRUPTS_OFF, u32::MAX);
        card.set(RECEIVE, 0);
        if !card.linked() {
            card.set(CONTROL, card.get(CONTROL) | 1 << 5 | 1 << 6);
        }
        for i in 0..128 {
            card.set(MULTICAST + 4 * i, 0);
        }
        let (low, high) = (card.get(ADDRESS).to_le_bytes(), card.get(ADDRESS + 4).to_le_bytes());
        card.address = u64::from_be_bytes([0, 0, low[0], low[1], low[2], low[3], high[0], high[1]]);
        unsafe {
            for i in 0..RECEIVED {
                (*shared).receive[i] = [&raw const (*shared).received[i] as u64, 0];
            }
            for i in 0..SENT {
                (*shared).send[i] = [&raw const (*shared).sent[i] as u64, DONE];
            }
            card.ring(RECEIVE_RING, &raw const (*shared).receive as u64, RECEIVED, RECEIVED - 1);
            card.ring(SEND_RING, &raw const (*shared).send as u64, SENT, 0);
        }
        card.set(SEND_GAP, 0x0060_200a);
        card.set(SEND, SEND_ON);
        Some(card)
    }

    fn get(&self, register: usize) -> u32 {
        unsafe { ((self.registers + register) as *const u32).read_volatile() }
    }

    fn set(&self, register: usize, value: u32) {
        fence(Ordering::SeqCst);
        unsafe { ((self.registers + register) as *mut u32).write_volatile(value) }
    }

    fn ring(&self, ring: usize, address: u64, entries: usize, tail: usize) {
        self.set(ring, address as u32);
        self.set(ring + 4, (address >> 32) as u32);
        self.set(ring + LENGTH, 16 * entries as u32);
        self.set(ring + HEAD, 0);
        self.set(ring + TAIL, tail as u32);
    }

    /// Whether the cable is in. VirtualBox puts it in five seconds after the start, unless its
    /// settings say otherwise (scripts/virtualbox.sh).
    pub fn linked(&self) -> bool {
        self.get(STATUS) & LINK != 0
    }

    /// Turns the card on or off. Frames from before are lost.
    pub fn turn(&mut self, on: bool) {
        self.on = on;
        self.set(RECEIVE, if on { RECEIVE_ON } else { 0 });
        if !on {
            (1..ADDRESSES).for_each(|n| self.set(ADDRESS + 8 * n + 4, 0));
        }
        while self.received().is_some() {
            self.done();
        }
    }

    /// Takes frames for this address too. False if there are too many.
    pub fn also(&mut self, address: u64) -> bool {
        let [_, _, bytes @ ..] = address.to_be_bytes();
        let low = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let high = 1 << 31 | u32::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        let place = |n: usize| ADDRESS + 8 * n;
        let there = (0..ADDRESSES).any(|n| self.get(place(n)) == low && self.get(place(n) + 4) == high);
        let free = (1..ADDRESSES).find(|&n| self.get(place(n) + 4) >> 31 == 0);
        if let (false, Some(n)) = (there, free) {
            self.set(place(n), low);
            self.set(place(n) + 4, high);
        }
        there || free.is_some()
    }

    /// The length of the entry that comes next, if the card has filled it.
    fn received(&self) -> Option<usize> {
        let state = unsafe { (&raw const (*self.shared).receive[self.next_received][1]).read_volatile() };
        fence(Ordering::SeqCst);
        // Broken and divided frames count as empty ones.
        let whole = state >> 33 & 1 == 1 && state >> 40 & 0xff == 0;
        (state & DONE != 0).then_some(if whole { (state & 0xffff) as usize } else { 0 })
    }

    /// Gives the entry back to the card.
    fn done(&mut self) {
        let entry = unsafe { &raw mut (*self.shared).receive[self.next_received][1] };
        unsafe { entry.write_volatile(0) };
        self.set(RECEIVE_RING + TAIL, self.next_received as u32);
        self.next_received = (self.next_received + 1) % RECEIVED;
    }

    /// The length of the frame that has waited longest, 0 if there is none.
    pub fn waiting(&mut self) -> usize {
        while self.on {
            match self.received() {
                None => break,
                Some(len @ 14..=FRAME_SIZE) => return len,
                Some(_) => self.done(),
            }
        }
        0
    }

    pub fn receive(&mut self, frame: &mut [u8; FRAME_SIZE]) -> Option<usize> {
        let len = self.waiting();
        if len == 0 {
            return None;
        }
        let from = unsafe { &raw const (*self.shared).received[self.next_received] as *const u8 };
        unsafe { from.copy_to_nonoverlapping(frame.as_mut_ptr(), len) };
        self.done();
        Some(len)
    }

    pub fn send(&mut self, frame: &[u8]) {
        let i = self.next_sent;
        let state = unsafe { &raw mut (*self.shared).send[i][1] };
        if frame.len() > FRAME_SIZE || unsafe { state.read_volatile() } & DONE == 0 {
            return; // lost: the card is too slow
        }
        unsafe {
            let to = &raw mut (*self.shared).sent[i] as *mut u8;
            to.copy_from_nonoverlapping(frame.as_ptr(), frame.len());
            // The whole frame, with a checksum, and tell us when it is done.
            state.write_volatile(frame.len() as u64 | (1 | 2 | 8) << 24);
        }
        self.next_sent = (i + 1) % SENT;
        self.set(SEND_RING + TAIL, self.next_sent as u32);
    }
}
