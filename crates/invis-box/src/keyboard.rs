//! A PS/2 keyboard with a US layout, giving the bytes that a terminal would.

use crate::cpu::{in8, out8};

const DATA: u16 = 0x60;
const STATUS: u16 = 0x64;

/// The characters of keys 0x02-0x35, without and with Shift. 0 is no character.
const PLAIN: &[u8; 52] = b"1234567890-=\x7f\tqwertyuiop[]\n\0asdfghjkl;'`\0\\zxcvbnm,./";
const SHIFT: &[u8; 52] = b"!@#$%^&*()_+\x7f\tQWERTYUIOP{}\n\0ASDFGHJKL:\"~\0|ZXCVBNM<>?";
/// Keys 0x47-0x53: the number pad, with Num Lock on and off.
const PAD: &[u8; 13] = b"789-456+1230.";
const PAD_OFF: [&[u8]; 13] = [
    b"\x1b[H", b"\x1b[A", b"\x1b[5~", b"-", b"\x1b[D", b"", b"\x1b[C", b"+", b"\x1b[F", b"\x1b[B",
    b"\x1b[6~", b"", b"\x1b[3~",
];

const WAITING: usize = 256;

pub struct Keyboard {
    bytes: [u8; WAITING],
    first: usize,
    count: usize,
    shift: [bool; 2],
    control: bool,
    caps: bool,
    numbers: bool,
    /// The last code was 0xe0: what comes is one of the keys added later.
    extended: bool,
    /// Codes to leave out, after 0xe1 (Pause).
    skip: u8,
}

impl Keyboard {
    pub fn new() -> Self {
        out8(STATUS, 0xa7); // the mouse stays quiet until the desktop needs it
        while in8(STATUS) & 1 != 0 {
            in8(DATA); // typed before we were there
        }
        Keyboard {
            bytes: [0; WAITING],
            first: 0,
            count: 0,
            shift: [false; 2],
            control: false,
            caps: false,
            numbers: false,
            extended: false,
            skip: 0,
        }
    }

    /// Takes in what has been typed. While there is no room it waits in the keyboard.
    pub fn poll(&mut self) {
        while self.count < WAITING - 8 {
            let status = in8(STATUS);
            if status & 1 == 0 {
                break;
            }
            let code = in8(DATA);
            if status & 0x20 == 0 {
                self.code(code);
            }
        }
    }

    pub fn waiting(&self) -> bool {
        self.count > 0
    }

    pub fn take(&mut self) -> Option<u8> {
        if self.count == 0 {
            return None;
        }
        let byte = self.bytes[self.first];
        self.first = (self.first + 1) % WAITING;
        self.count -= 1;
        Some(byte)
    }

    fn give(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.bytes[(self.first + self.count) % WAITING] = *byte;
            self.count += 1;
        }
    }

    fn code(&mut self, code: u8) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        let extended = core::mem::replace(&mut self.extended, false);
        let (key, pressed) = (code & 0x7f, code & 0x80 == 0);
        match code {
            0xe0 => return self.extended = true,
            0xe1 => return self.skip = 2,
            _ => {}
        }
        match key {
            // Print Screen and the arrows send false Shift keys, with 0xe0.
            0x2a if !extended => self.shift[0] = pressed,
            0x36 if !extended => self.shift[1] = pressed,
            0x1d => self.control = pressed,
            _ if !pressed => {}
            0x3a => self.caps = !self.caps,
            0x45 => self.numbers = !self.numbers,
            0x01 => self.give(b"\x1b"),
            0x39 => self.give(if self.control { b"\0" } else { b" " }),
            0x37 if !extended => self.give(b"*"),
            0x47..=0x53 => {
                let key = usize::from(key - 0x47);
                if !extended && self.numbers {
                    self.give(&PAD[key..=key]);
                } else {
                    self.give(PAD_OFF[key]);
                }
            }
            0x02..=0x35 => {
                let key = usize::from(key - 2);
                let shift = self.shift[0] || self.shift[1];
                let letter = PLAIN[key].is_ascii_lowercase();
                let byte = if shift != (letter && self.caps) { SHIFT[key] } else { PLAIN[key] };
                match byte {
                    0 => {}
                    b'@'..=b'~' if self.control => self.give(&[byte & 0x1f]),
                    _ => self.give(&[byte]),
                }
            }
            _ => {}
        }
    }
}
