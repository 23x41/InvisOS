//! The console's output: a screen of text that knows the escape sequences our programs use,
//! and remembers what scrolls off. It is drawn as graphics on VirtualBox's display, with the
//! letters of the PC's own font, or where there is no such display as 80 x 25 text. Every byte also
//! goes to the first serial port, if there is one.

use crate::cpu::{self, in8, in16, out8, out16, pci_find};

const TEXT: *mut u16 = 0xb8000 as *mut u16;
/// What the hardware shows, since writing to it is slow; then the lines, in a ring. This
/// memory is free: see boot.rs.
const SHOWN: *mut u16 = 0x30_0000 as *mut u16;
const SHOWN_CELLS: usize = 0x8000;
const LINES: *mut u16 = 0x31_0000 as *mut u16;
const LINES_CELLS: usize = 0x7_8000;

/// The largest screen that this has memory for.
const WIDTH_MOST: usize = 2560;
const HEIGHT_MOST: usize = 1600;
const LETTER_WIDTH: usize = 8;
const LETTER_HEIGHT: usize = 16;
/// The PC's sixteen colours, as the display takes them.
const COLOURS: [u32; 16] = [
    0x000000, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xaa5500, 0xaaaaaa, 0x555555,
    0x5555ff, 0x55ff55, 0x55ffff, 0xff5555, 0xff55ff, 0xffff55, 0xffffff,
];

/// Light grey on black.
const PLAIN: u8 = 7;
const SERIAL: u16 = 0x3f8;
const NUMBERS: usize = 4;
/// A program turns this on to be told of pasting: our editor. The wheel is then for it.
const PASTE_MODE: usize = 2004;

unsafe extern "C" {
    /// Filled in by scripts/box_disk.py: the width and height wanted, and how many times
    /// larger the letters are.
    static screen_size: [u16; 3];
    /// The BIOS's letters, 16 bytes each: offset and segment.
    static font_place: [u16; 2];
}

/// The display as rows of pixels.
struct Graphics {
    pixels: *mut u32,
    width: usize,
    height: usize,
    font: *const u8,
    scale: usize,
}

enum State {
    Text,
    /// After ESC.
    Escape,
    /// After ESC [, up to the letter that ends it.
    Sequence,
}

pub struct Screen {
    graphics: Option<Graphics>,
    /// A program draws: the text stays in memory.
    pub drawing: bool,
    columns: usize,
    rows: usize,
    /// Lines in the ring, the one at the top of the screen, and how many above it are known.
    lines: usize,
    top: usize,
    history: usize,
    /// How many lines back one is looking.
    back: usize,
    row: usize,
    /// `columns` after the last column was written: the next character starts a new line.
    column: usize,
    colour: u8,
    reverse: bool,
    state: State,
    private: bool,
    numbers: [usize; NUMBERS],
    count: usize,
    /// PASTE_MODE is on.
    pub editing: bool,
    /// A character of several bytes: what is known of it, and how many are to come.
    character: u32,
    more: u8,
    serial: bool,
}

/// Sets a register of VirtualBox's display, which is that of Bochs.
fn display(register: u16, value: u16) {
    out16(0x1ce, register);
    out16(0x1cf, value);
}

impl Graphics {
    fn start() -> Option<Graphics> {
        // VirtualBox's, or QEMU's
        let card = pci_find(0xbeef_80ee).or_else(|| pci_find(0x1111_1234))?;
        out16(0x1ce, 0);
        if in16(0x1cf) & 0xfff0 != 0xb0c0 {
            return None;
        }
        let ([width, height, scale], [offset, segment]) = unsafe { (screen_size, font_place) };
        let width = usize::from(width).clamp(640, WIDTH_MOST);
        let height = usize::from(height).clamp(400, HEIGHT_MOST);
        for (register, value) in [(4, 0), (1, width as u16), (2, height as u16), (3, 32), (4, 0x41)] {
            display(register, value);
        }
        let pixels = (cpu::pci(card, 0x10) & !15) as usize;
        cpu::cache(pixels, 4 * width * height);
        Some(Graphics {
            pixels: pixels as *mut u32,
            width,
            height,
            font: (usize::from(segment) * 16 + usize::from(offset)) as *const u8,
            scale: usize::from(scale).clamp(1, 4),
        })
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe { core::slice::from_raw_parts_mut(self.pixels, self.width * self.height) }
    }

    fn draw(&self, column: usize, row: usize, cell: u16) {
        let (letter, ink) = (usize::from(cell & 0xff), usize::from(cell >> 8));
        let (ink, paper) = (COLOURS[ink & 15], COLOURS[ink >> 4]);
        let (width, height) = (LETTER_WIDTH * self.scale, LETTER_HEIGHT * self.scale);
        for y in 0..height {
            let line = unsafe { self.font.add(letter * LETTER_HEIGHT + y / self.scale).read() };
            let start = (row * height + y) * self.width + column * width;
            for x in 0..width {
                let colour = if line >> (7 - x / self.scale) & 1 == 1 { ink } else { paper };
                unsafe { self.pixels.add(start + x).write_volatile(colour) };
            }
        }
    }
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
        let graphics = Graphics::start();
        let (columns, rows) = match &graphics {
            Some(Graphics { width, height, scale, .. }) => {
                (width / (LETTER_WIDTH * scale), height / (LETTER_HEIGHT * scale))
            }
            None => {
                out8(0x3d4, 10); // its own cursor off
                out8(0x3d5, 0x20);
                (80, 25)
            }
        };
        let mut screen = Screen {
            graphics,
            drawing: false,
            columns,
            rows,
            lines: LINES_CELLS / columns,
            top: 0,
            history: 0,
            back: 0,
            row: 0,
            column: 0,
            colour: PLAIN,
            reverse: false,
            state: State::Text,
            private: false,
            numbers: [0; NUMBERS],
            count: 0,
            editing: false,
            character: 0,
            more: 0,
            serial,
        };
        unsafe { core::slice::from_raw_parts_mut(SHOWN, SHOWN_CELLS) }.fill(0);
        screen.erase(0, columns * rows);
        screen.flush();
        screen
    }

    /// Rows in the upper 16 bits, columns in the lower.
    pub fn size(&self) -> u64 {
        (self.rows << 16 | self.columns) as u64
    }

    /// The pixels and the width and height, if this display has any.
    pub fn picture(&mut self) -> Option<(&mut [u32], usize, usize)> {
        let graphics = self.graphics.as_mut()?;
        let (width, height) = (graphics.width, graphics.height);
        Some((graphics.pixels(), width, height))
    }

    /// Puts a picture in the middle, or as much of its middle as fits. `row` is the bytes from one of
    /// its rows to the next. False if no program draws.
    ///
    /// # Safety
    /// All of the picture must be memory that nothing else uses now.
    pub unsafe fn show(&mut self, picture: *const u8, width: usize, height: usize, row: usize) -> bool {
        let Some(graphics) = self.graphics.as_mut().filter(|_| self.drawing) else { return false };
        let place = |size: usize, room: usize| (size.saturating_sub(room) / 2, room.saturating_sub(size) / 2);
        let ((from_x, to_x), (from_y, to_y)) = (place(width, graphics.width), place(height, graphics.height));
        let columns = width.min(graphics.width);
        for y in 0..height.min(graphics.height) {
            unsafe {
                let from = picture.add((from_y + y) * row + 4 * from_x);
                let to = graphics.pixels.add((to_y + y) * graphics.width + to_x);
                core::ptr::copy_nonoverlapping(from, to.cast(), 4 * columns);
            }
        }
        true
    }

    /// The PC's letters, 16 bytes each.
    pub fn letters(&self) -> [u8; 256 * LETTER_HEIGHT] {
        let [offset, segment] = unsafe { font_place };
        let font = (usize::from(segment) * 16 + usize::from(offset)) as *const u8;
        unsafe { font.cast::<[u8; 256 * LETTER_HEIGHT]>().read() }
    }

    /// Gives the display to a program that draws, all black, or brings back the text.
    pub fn draw(&mut self, drawing: bool) {
        let Some(graphics) = &mut self.graphics else { return };
        graphics.pixels().fill(0);
        self.drawing = drawing;
        // Nothing of the text is there now, so all of it is drawn at the next flush.
        unsafe { core::slice::from_raw_parts_mut(SHOWN, SHOWN_CELLS) }.fill(0);
        self.flush();
    }

    /// The cell at `place`, counted along the rows from the top left, `back` lines ago.
    fn cell(&mut self, place: usize, back: usize) -> &mut u16 {
        let line = (self.top + self.lines - back + place / self.columns) % self.lines;
        unsafe { &mut *LINES.add(line * self.columns + place % self.columns) }
    }

    /// Where the cursor is, as a place.
    fn here(&self) -> usize {
        self.row * self.columns + self.column.min(self.columns - 1)
    }

    /// Brings the hardware up to date.
    pub fn flush(&mut self) {
        if self.drawing {
            return;
        }
        let cursor = if self.back == 0 { self.here() } else { usize::MAX };
        for place in 0..self.columns * self.rows {
            let mut cell = *self.cell(place, self.back);
            if place == cursor {
                cell = cell & 0xff | cell << 4 & 0x7000 | cell >> 4 & 0x0f00;
            }
            let shown = unsafe { &mut *SHOWN.add(place) };
            if *shown == cell {
                continue;
            }
            *shown = cell;
            match &self.graphics {
                Some(graphics) => graphics.draw(place % self.columns, place / self.columns, cell),
                None => unsafe { TEXT.add(place).write_volatile(cell) },
            }
        }
    }

    /// Looks `lines` further back, or forward if it is under 0.
    pub fn scroll(&mut self, lines: isize) {
        self.back = self.back.saturating_add_signed(lines).min(self.history);
    }

    /// Looks at what is written now.
    pub fn look_now(&mut self) {
        self.back = 0;
    }

    pub fn page(&self) -> isize {
        self.rows as isize - 1
    }

    fn attribute(&self) -> u8 {
        if self.reverse { self.colour << 4 & 0x70 | self.colour >> 4 } else { self.colour }
    }

    fn erase(&mut self, from: usize, to: usize) {
        let blank = u16::from(self.attribute()) << 8 | u16::from(b' ');
        for place in from..to {
            *self.cell(place, 0) = blank;
        }
    }

    /// Sends a byte to the serial port only.
    pub fn send(&self, byte: u8) {
        if self.serial {
            let mut patience = 100_000;
            while in8(SERIAL + 5) & 0x20 == 0 && patience > 0 {
                patience -= 1;
            }
            out8(SERIAL, byte);
        }
    }

    pub fn put(&mut self, byte: u8) {
        self.send(byte);
        match self.state {
            State::Text => self.text(byte),
            State::Escape => {
                self.state = if byte == b'[' { State::Sequence } else { State::Text };
                self.numbers = [0; NUMBERS];
                self.count = 0;
                self.private = false;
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
            8 => self.column = self.column.min(self.columns - 1).saturating_sub(1),
            b'\t' => self.column = (self.column / 8 * 8 + 8).min(self.columns - 1),
            b' '..=b'~' => self.character(byte),
            _ => {}
        }
        self.more = 0;
    }

    fn character(&mut self, byte: u8) {
        if self.column == self.columns {
            self.column = 0;
            self.line_feed();
        }
        let cell = u16::from(self.attribute()) << 8 | u16::from(byte);
        *self.cell(self.here(), 0) = cell;
        self.column += 1;
    }

    fn line_feed(&mut self) {
        if self.row < self.rows - 1 {
            self.row += 1;
            return;
        }
        self.top = (self.top + 1) % self.lines;
        self.history = (self.history + 1).min(self.lines - self.rows);
        if self.back > 0 {
            self.scroll(1); // who looks back keeps seeing the same
        }
        self.erase((self.rows - 1) * self.columns, self.rows * self.columns);
    }

    fn sequence(&mut self, byte: u8) {
        match byte {
            b'0'..=b'9' => {
                let number = &mut self.numbers[self.count];
                *number = (*number * 10 + usize::from(byte - b'0')).min(9999);
            }
            b';' => self.count = (self.count + 1).min(NUMBERS - 1),
            b'?' => self.private = true,
            b'@'..=b'~' => {
                self.state = State::Text;
                if !self.private {
                    self.command(byte);
                } else if self.numbers[0] == PASTE_MODE {
                    self.editing = byte == b'h';
                }
            }
            _ => {}
        }
    }

    fn command(&mut self, letter: u8) {
        let first = self.numbers[0];
        let steps = first.max(1);
        match letter {
            b'A' => self.row = self.row.saturating_sub(steps),
            b'B' => self.row = (self.row + steps).min(self.rows - 1),
            b'C' => self.column = (self.column + steps).min(self.columns - 1),
            b'D' => self.column = self.column.min(self.columns - 1).saturating_sub(steps),
            b'H' | b'f' => {
                self.row = steps.min(self.rows) - 1;
                self.column = self.numbers[1].clamp(1, self.columns) - 1;
            }
            b'J' | b'K' => {
                let here = self.here();
                let line = self.row * self.columns;
                let (start, end) = match letter {
                    b'J' => (0, self.rows * self.columns),
                    _ => (line, line + self.columns),
                };
                match first {
                    0 => self.erase(here, end),
                    1 => self.erase(start, here + 1),
                    _ => self.erase(start, end),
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

impl core::fmt::Write for Screen {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        text.bytes().for_each(|byte| self.put(byte));
        Ok(())
    }
}
