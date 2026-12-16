//! The console's output: a text screen of 80 x 25 that knows the escape sequences our
//! programs use, with a copy of every byte on the first serial port, if there is one.

use crate::cpu::{in8, out8};

const COLUMNS: usize = 80;
const ROWS: usize = 25;
const CELLS: usize = COLUMNS * ROWS;
const VIDEO: *mut u16 = 0xb8000 as *mut u16;
/// Light grey on black.
const PLAIN: u8 = 7;
const SERIAL: u16 = 0x3f8;
const NUMBERS: usize = 4;

enum State {
    Text,
    /// After ESC.
    Escape,
    /// After ESC [, up to the letter that ends it.
    Sequence,
}

pub struct Screen {
    cells: [u16; CELLS],
    /// What the hardware shows, since writing to it is slow.
    shown: [u16; CELLS],
    shown_cursor: usize,
    row: usize,
    /// COLUMNS after the last column was written: the next character starts a new line.
    column: usize,
    colour: u8,
    reverse: bool,
    state: State,
    numbers: [usize; NUMBERS],
    count: usize,
    /// A character of several bytes: what is known of it, and how many are to come.
    character: u32,
    more: u8,
    serial: bool,
}

impl Screen {
    pub fn new() -> Self {
        // The serial port is there if it remembers a byte. 115200 baud, 8 bits.
        out8(SERIAL + 7, 0x5a);
        let serial = in8(SERIAL + 7) == 0x5a;
        if serial {
            for (register, value) in [(1, 0), (3, 0x80), (0, 1), (1, 0), (3, 3), (2, 7), (4, 3)] {
                out8(SERIAL + register, value);
            }
        }
        let mut screen = Screen {
            cells: [blank(PLAIN); CELLS],
            shown: [0; CELLS],
            shown_cursor: CELLS,
            row: 0,
            column: 0,
            colour: PLAIN,
            reverse: false,
            state: State::Text,
            numbers: [0; NUMBERS],
            count: 0,
            character: 0,
            more: 0,
            serial,
        };
        screen.flush();
        screen
    }

    /// Brings the hardware up to date.
    pub fn flush(&mut self) {
        for (i, (cell, shown)) in self.cells.iter().zip(&mut self.shown).enumerate() {
            if cell != shown {
                unsafe { VIDEO.add(i).write_volatile(*cell) };
                *shown = *cell;
            }
        }
        let cursor = self.at(self.column);
        if cursor != self.shown_cursor {
            self.shown_cursor = cursor;
            for (register, value) in [(14, cursor >> 8), (15, cursor)] {
                out8(0x3d4, register);
                out8(0x3d5, value as u8);
            }
        }
    }

    /// The cell in a column of this row.
    fn at(&self, column: usize) -> usize {
        self.row * COLUMNS + column.min(COLUMNS - 1)
    }

    fn attribute(&self) -> u8 {
        if self.reverse { self.colour << 4 & 0x70 | self.colour >> 4 } else { self.colour }
    }

    pub fn put(&mut self, byte: u8) {
        if self.serial {
            let mut patience = 100_000;
            while in8(SERIAL + 5) & 0x20 == 0 && patience > 0 {
                patience -= 1;
            }
            out8(SERIAL, byte);
        }
        match self.state {
            State::Text => self.text(byte),
            State::Escape => {
                self.state = if byte == b'[' { State::Sequence } else { State::Text };
                self.numbers = [0; NUMBERS];
                self.count = 0;
            }
            State::Sequence => self.sequence(byte),
        }
    }

    fn text(&mut self, byte: u8) {
        match byte {
            0x80..0xc0 if self.more > 0 => {
                self.character = self.character << 6 | u32::from(byte & 0x3f);
                self.more -= 1;
                // InvisOS's own characters, and others of no width, stay invisible.
                if self.more == 0
                    && !matches!(self.character, 0x200b..=0x200f | 0x2060 | 0xfeff | 0x180e)
                {
                    self.character(b'?');
                }
                return;
            }
            0xc0.. => {
                self.more = (byte.leading_ones() as u8 - 1).min(3);
                self.character = u32::from(byte) & (0x3f >> self.more);
                return;
            }
            0x1b => self.state = State::Escape,
            b'\n' => {
                self.column = 0;
                self.line_feed();
            }
            b'\r' => self.column = 0,
            8 => self.column = self.column.min(COLUMNS - 1).saturating_sub(1),
            b'\t' => self.column = (self.column / 8 * 8 + 8).min(COLUMNS - 1),
            b' '..=b'~' => self.character(byte),
            _ => {}
        }
        self.more = 0;
    }

    fn character(&mut self, byte: u8) {
        if self.column == COLUMNS {
            self.column = 0;
            self.line_feed();
        }
        self.cells[self.at(self.column)] = u16::from(self.attribute()) << 8 | u16::from(byte);
        self.column += 1;
    }

    fn line_feed(&mut self) {
        if self.row < ROWS - 1 {
            self.row += 1;
            return;
        }
        let empty = blank(self.attribute());
        self.cells.copy_within(COLUMNS.., 0);
        self.cells[CELLS - COLUMNS..].fill(empty);
    }

    fn sequence(&mut self, byte: u8) {
        match byte {
            b'0'..=b'9' => {
                let number = &mut self.numbers[self.count];
                *number = (*number * 10 + usize::from(byte - b'0')).min(9999);
            }
            b';' => self.count = (self.count + 1).min(NUMBERS - 1),
            b'@'..=b'~' => {
                self.state = State::Text;
                self.command(byte);
            }
            _ => {} // such as the ? of ESC [ ? 25 h
        }
    }

    fn command(&mut self, letter: u8) {
        let first = self.numbers[0];
        let steps = first.max(1);
        let erased = blank(self.attribute());
        match letter {
            b'A' => self.row = self.row.saturating_sub(steps),
            b'B' => self.row = (self.row + steps).min(ROWS - 1),
            b'C' => self.column = (self.column + steps).min(COLUMNS - 1),
            b'D' => self.column = self.column.min(COLUMNS - 1).saturating_sub(steps),
            b'H' | b'f' => {
                self.row = steps.min(ROWS) - 1;
                self.column = self.numbers[1].clamp(1, COLUMNS) - 1;
            }
            b'J' | b'K' => {
                let here = self.at(self.column);
                let (start, end) = if letter == b'J' { (0, CELLS) } else { (self.at(0), self.at(COLUMNS) + 1) };
                match first {
                    0 => self.cells[here..end].fill(erased),
                    1 => self.cells[start..=here].fill(erased),
                    _ => self.cells[start..end].fill(erased),
                }
            }
            b'm' => {
                for i in 0..=self.count {
                    self.style(self.numbers[i]);
                }
            }
            _ => {}
        }
    }

    fn style(&mut self, number: usize) {
        // The PC has red and blue the other way round.
        let colour = |n: usize| [0, 4, 2, 6, 1, 5, 3, 7][n % 10 % 8];
        match number {
            0 => (self.colour, self.reverse) = (PLAIN, false),
            1 => self.colour |= 8,
            7 => self.reverse = true,
            22 => self.colour &= !8,
            27 => self.reverse = false,
            30..=37 => self.colour = self.colour & 0xf8 | colour(number),
            39 => self.colour = self.colour & 0xf8 | PLAIN,
            40..=47 => self.colour = self.colour & 0x0f | colour(number) << 4,
            49 => self.colour &= 0x0f,
            _ => {}
        }
    }
}

fn blank(attribute: u8) -> u16 {
    u16::from(attribute) << 8 | u16::from(b' ')
}

impl core::fmt::Write for Screen {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        text.bytes().for_each(|byte| self.put(byte));
        Ok(())
    }
}
