//! Disks on the two IDE channels, moved a word at a time by the processor.

use crate::cpu::{in_words, in8, out_words, out8};

pub const SECTOR: usize = 512;

#[derive(Clone, Copy)]
pub struct Disk {
    port: u16,
    control: u16,
    second: bool,
    /// It takes 48-bit sector numbers; otherwise 28 bits, up to 128 GiB.
    long: bool,
    pub sectors: u64,
}

const BUSY: u8 = 0x80;
const READY: u8 = 0x40;
const FAULT: u8 = 0x20;
const DATA: u8 = 0x08;
const ERROR: u8 = 0x01;

impl Disk {
    /// The disk in one of the four places, if there is one.
    pub fn find(place: usize) -> Option<Disk> {
        let (port, control) = [(0x1f0, 0x3f6), (0x170, 0x376)][place / 2];
        let mut disk = Disk { port, control, second: place % 2 == 1, long: false, sectors: 0 };
        if in8(port + 7) == 0xff {
            return None; // no channel
        }
        out8(control, 2); // no interrupts: we ask
        disk.select(0);
        for register in 2..6 {
            out8(port + register, 0);
        }
        out8(port + 7, 0xec);
        if in8(port + 7) == 0 || !disk.wait(DATA) {
            return None; // nothing there, or a CD drive
        }
        let mut about = [0; SECTOR];
        in_words(port, &mut about);
        let word = |n: usize| u64::from(u16::from_le_bytes([about[2 * n], about[2 * n + 1]]));
        disk.long = word(83) >> 10 & 1 == 1;
        disk.sectors = if disk.long {
            word(100) | word(101) << 16 | word(102) << 32 | word(103) << 48
        } else {
            word(60) | word(61) << 16
        };
        (disk.sectors > 0).then_some(disk)
    }

    fn select(&self, bits: u8) {
        out8(self.port + 6, bits | u8::from(self.second) << 4);
        for _ in 0..5 {
            in8(self.control); // it may take 400 ns to answer
        }
    }

    /// Waits until the disk isn't busy and has `wanted`. False if it failed.
    fn wait(&self, wanted: u8) -> bool {
        for _ in 0..4 {
            in8(self.control);
        }
        for _ in 0..100_000_000 {
            let status = in8(self.port + 7);
            if status & BUSY != 0 {
                continue;
            }
            if status & (ERROR | FAULT) != 0 {
                return false;
            }
            if status & wanted == wanted {
                return true;
            }
        }
        false
    }

    /// Starts `commands[0]`, or `commands[1]` with a 48-bit number, on at most 255 sectors.
    fn command(&self, commands: [u8; 2], sector: u64, count: usize) -> bool {
        let top = if self.long { 0 } else { (sector >> 24) as u8 & 15 };
        self.select(0x40 | top);
        if !self.wait(READY) {
            return false;
        }
        let bytes = sector.to_le_bytes();
        if self.long {
            for (register, value) in [(2, 0), (3, bytes[3]), (4, bytes[4]), (5, bytes[5])] {
                out8(self.port + register, value);
            }
        }
        for (register, value) in [
            (2, count as u8), (3, bytes[0]), (4, bytes[1]), (5, bytes[2]),
            (7, commands[usize::from(self.long)]),
        ] {
            out8(self.port + register, value);
        }
        true
    }

    /// Reads whole sectors, at most 255.
    pub fn read(&self, sector: u64, data: &mut [u8]) -> bool {
        self.command([0x20, 0x24], sector, data.len() / SECTOR)
            && data.chunks_mut(SECTOR).all(|part| {
                let ready = self.wait(DATA);
                if ready {
                    in_words(self.port, part);
                }
                ready
            })
    }

    /// Writes whole sectors, and waits until they are really on the disk (Q25).
    pub fn write(&self, sector: u64, data: &[u8]) -> bool {
        self.command([0x30, 0x34], sector, data.len() / SECTOR)
            && data.chunks(SECTOR).all(|part| {
                let ready = self.wait(DATA);
                if ready {
                    out_words(self.port, part);
                }
                ready
            })
            && self.wait(READY)
            && {
                out8(self.port + 7, if self.long { 0xea } else { 0xe7 });
                self.wait(READY)
            }
    }
}
