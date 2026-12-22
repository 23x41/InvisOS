//! Intel's AC'97 sound card, which VirtualBox and QEMU can give a machine.

use crate::cpu::{in8, in16, out8, out16, out32, pci, pci_find};
use core::ptr::addr_of_mut;
use core::sync::atomic::{Ordering, fence};
use invis_vm::{SOUND_AHEAD, SOUND_BLOCK};

/// Volumes, 0 for full.
const MASTER: u16 = 0x02;
const SAMPLES: u16 = 0x18;
/// The registers of what plays: its list, its place in that, the last entry, and control.
const LIST: u16 = 0x10;
const PLACE: u16 = 0x14;
const LAST: u16 = 0x15;
const STATE: u16 = 0x16;
const CONTROL: u16 = 0x1b;
const EVERYTHING: u16 = 0x2c;

const PLAY: u8 = 1;
const RESET: u8 = 2;
const STOPPED: u16 = 1;

/// The card's list always has 32 entries. They share the few buffers that can wait.
const ENTRIES: usize = 32;
const BUFFERS: usize = 4;
const _: () = assert!(SOUND_AHEAD < BUFFERS);

#[repr(C, align(8))]
struct Shared {
    /// An address, and then how many samples of 16 bits.
    list: [[u32; 2]; ENTRIES],
    buffers: [[u8; SOUND_BLOCK]; BUFFERS],
}

static mut SHARED: Shared = Shared { list: [[0; 2]; ENTRIES], buffers: [[0; SOUND_BLOCK]; BUFFERS] };

pub struct Sound {
    port: u16,
    shared: *mut Shared,
    pub on: bool,
    next: usize,
    started: bool,
}

impl Sound {
    pub fn find() -> Option<Sound> {
        let device = pci_find(0x2415_8086)?;
        let command = pci(device, 4);
        out32(0xcf8, 1 << 31 | device << 11 | 4);
        out32(0xcfc, command & 0xffff | 5); // its ports, and its way to memory
        let [mixer, port] = [0x10, 0x14].map(|register| (pci(device, register) & !3) as u16);
        out32(port + EVERYTHING, 2);
        out16(mixer, 0);
        out16(mixer + MASTER, 0);
        out16(mixer + SAMPLES, 0x0808);
        let shared = addr_of_mut!(SHARED);
        for i in 0..ENTRIES {
            unsafe {
                let buffer = &raw const (*shared).buffers[i % BUFFERS] as u32;
                (*shared).list[i] = [buffer, SOUND_BLOCK as u32 / 2];
            }
        }
        Some(Sound { port, shared, on: false, next: 0, started: false })
    }

    /// Turns it on, with nothing to play, or off.
    pub fn turn(&mut self, on: bool) {
        out8(self.port + CONTROL, 0);
        out8(self.port + CONTROL, RESET);
        (0..1000).any(|_| in8(self.port + CONTROL) & RESET == 0);
        out32(self.port + LIST, unsafe { &raw const (*self.shared).list } as u32);
        (self.on, self.next, self.started) = (on, 0, false);
    }

    /// How many more blocks can wait.
    pub fn room(&self) -> usize {
        if !self.started || in16(self.port + STATE) & STOPPED != 0 {
            return SOUND_AHEAD;
        }
        let waiting = (self.next + ENTRIES - usize::from(in8(self.port + PLACE))) % ENTRIES;
        SOUND_AHEAD.saturating_sub(waiting)
    }

    pub fn play(&mut self, samples: &[u8; SOUND_BLOCK]) -> bool {
        if !self.on || self.room() == 0 {
            return false;
        }
        unsafe { (&raw mut (*self.shared).buffers[self.next % BUFFERS]).write_volatile(*samples) };
        fence(Ordering::SeqCst);
        out16(self.port + STATE, 0x1c);
        out8(self.port + LAST, self.next as u8);
        if !self.started {
            self.started = true;
            out8(self.port + CONTROL, PLAY);
        }
        self.next = (self.next + 1) % ENTRIES;
        true
    }
}
