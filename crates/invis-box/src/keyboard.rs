//! A PS/2 keyboard with a US layout, giving the bytes that a terminal would, and a PS/2 mouse,
//! which comes the same way.

use crate::cpu::{in8, out8};
use invis_vm::{key, pointer};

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
/// Messages of the mouse that can wait.
const MOVES: usize = 64;

/// Buttons, how far right and down, and the wheel; or a key.
#[derive(Clone, Copy)]
enum Move {
    Pointer(u8, i16, i16, i8),
    Key(u8, bool),
}

/// Waits until the controller can be written to, or has something to read.
fn ready(to_read: bool) -> bool {
    (0..100_000).any(|_| if to_read { in8(STATUS) & 1 != 0 } else { in8(STATUS) & 2 == 0 })
}

fn controller(port: u16, value: u8) {
    ready(false);
    out8(port, value);
}

/// Sends a byte to the mouse, and returns whether it has taken it.
fn tell_mouse(value: u8) -> bool {
    controller(STATUS, 0xd4);
    controller(DATA, value);
    (0..10).any(|_| ready(true) && in8(DATA) == 0xfa)
}

/// Starts the mouse. Returns how many bytes it sends at a time: 4 with a wheel.
fn start_mouse() -> usize {
    controller(STATUS, 0xa8);
    // Setting these three rates in a row is how one asks for the wheel.
    let asked = [0xf3, 200, 0xf3, 100, 0xf3, 80, 0xf2].into_iter().all(tell_mouse);
    let wheel = asked && ready(true) && in8(DATA) == 3;
    tell_mouse(0xf4);
    if wheel { 4 } else { 3 }
}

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
    /// What the mouse has sent of its next message, and how long those are.
    mouse: [u8; 4],
    mouse_count: usize,
    mouse_length: usize,
    /// A program draws, and gets what the mouse does. Otherwise only the wheel counts.
    pointing: bool,
    /// It also gets which keys go down and up. Those that are down have a bit each.
    keys: bool,
    down: [u64; 4],
    /// The keyboard and the mouse are for guests: `bytes` has the codes of keys as they come.
    pub for_guests: bool,
    moves: [Move; MOVES],
    first_move: usize,
    move_count: usize,
    /// Steps of the wheel not used yet, above 0 for up, and pages with Shift and Page Up.
    pub wheel: isize,
    pub pages: isize,
}

impl Keyboard {
    pub fn new() -> Self {
        let mouse_length = start_mouse();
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
            mouse: [0; 4],
            mouse_count: 0,
            mouse_length,
            pointing: false,
            keys: false,
            down: [0; 4],
            for_guests: false,
            moves: [Move::Key(0, false); MOVES],
            first_move: 0,
            move_count: 0,
            wheel: 0,
            pages: 0,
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
            } else {
                self.mouse_byte(code);
            }
        }
    }

    /// Takes a byte from the mouse: its buttons, then how far it went, then the wheel.
    fn mouse_byte(&mut self, byte: u8) {
        if self.mouse_count == 0 && byte & 8 == 0 {
            return; // not the start of a message
        }
        self.mouse[self.mouse_count] = byte;
        self.mouse_count += 1;
        if self.mouse_count == self.mouse_length {
            self.mouse_count = 0;
            let [flags, x, y, wheel] = self.mouse;
            let wheel = if self.mouse_length == 4 { wheel as i8 } else { 0 };
            if !self.pointing && !self.for_guests {
                self.wheel -= isize::from(wheel);
            } else if flags & 0xc0 == 0 {
                // Nine bits each, the ninth among the flags; up is above 0.
                let x = i16::from(x) - (i16::from(flags) << 4 & 0x100);
                let y = i16::from(y) - (i16::from(flags) << 3 & 0x100);
                self.moved(flags & 7, x, -y, wheel);
            }
        }
    }

    /// Keeps a message, together with the last one if only the place is different.
    fn moved(&mut self, buttons: u8, x: i16, y: i16, wheel: i8) {
        if self.move_count > 0 {
            let last = &mut self.moves[(self.first_move + self.move_count - 1) % MOVES];
            if let Move::Pointer(old, old_x, old_y, old_wheel) = *last
                && (old == buttons && old_wheel == 0 && wheel == 0 || self.move_count == MOVES)
            {
                let (x, y) = (old_x.saturating_add(x), old_y.saturating_add(y));
                *last = Move::Pointer(buttons, x, y, old_wheel.saturating_add(wheel));
                return;
            }
        }
        self.keep(Move::Pointer(buttons, x, y, wheel));
    }

    /// If there is no room the oldest goes.
    fn keep(&mut self, message: Move) {
        if self.move_count == MOVES {
            self.first_move = (self.first_move + 1) % MOVES;
            self.move_count -= 1;
        }
        self.moves[(self.first_move + self.move_count) % MOVES] = message;
        self.move_count += 1;
    }

    /// A key went down or up. One that is held sends its code again and again; that isn't news.
    fn key(&mut self, number: u8, pressed: bool) {
        let (word, bit) = (usize::from(number >> 6), 1 << (number & 63));
        if self.keys && (self.down[word] & bit != 0) != pressed {
            self.down[word] ^= bit;
            self.keep(Move::Key(number, pressed));
        }
    }

    /// Whether to tell of keys too, from now on.
    pub fn tell_keys(&mut self, keys: bool) {
        self.keys = keys;
        self.down = [0; 4];
    }

    pub fn point(&mut self, pointing: bool) {
        self.pointing = pointing;
        self.move_count = 0;
        self.tell_keys(false);
    }

    /// Gives the keyboard and the mouse to guests, or back to the console. Nothing that was
    /// typed for one is for the other.
    pub fn give_to_guests(&mut self, guests: bool) {
        self.for_guests = guests;
        (self.first, self.count, self.move_count) = (0, 0, 0);
        self.down = [0; 4];
        (self.shift, self.control, self.extended, self.skip) = ([false; 2], false, false, 0);
    }

    pub fn has_moved(&self) -> bool {
        self.move_count > 0
    }

    /// The next message, as device register 8 gives it, or 0.
    pub fn take_move(&mut self) -> u64 {
        if self.move_count == 0 {
            return 0;
        }
        let message = self.moves[self.first_move];
        self.first_move = (self.first_move + 1) % MOVES;
        self.move_count -= 1;
        match message {
            Move::Pointer(buttons, x, y, wheel) => pointer(buttons, x, y, wheel),
            Move::Key(number, pressed) => key(number, pressed),
        }
    }

    /// Adds bytes as if they had been typed, if there is room.
    pub fn pretend(&mut self, bytes: &[u8]) {
        if self.count + bytes.len() <= WAITING - 8 {
            self.give(bytes);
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
        if self.for_guests {
            return self.give(&[code]);
        }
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
        // Print Screen and the arrows send false Shift keys, with 0xe0.
        if !(extended && matches!(key, 0x2a | 0x36)) {
            self.key(key | u8::from(extended) << 7, pressed);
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
            // F1 to F4
            0x3b..=0x3e => self.give(&[0x1b, b'O', b'P' + key - 0x3b]),
            0x47..=0x53 => {
                let key = usize::from(key - 0x47);
                let shift = self.shift[0] || self.shift[1];
                if shift && matches!(key, 2 | 10) {
                    self.pages += if key == 2 { 1 } else { -1 };
                } else if !extended && self.numbers {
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
