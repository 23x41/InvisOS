//! A sound card that nobody hears, for tests: what it plays goes into a WAV file, at the times
//! when it would have been heard. Where nothing was played there is silence.

use invis_vm::{SOUND_AHEAD, SOUND_BLOCK, SOUND_RATE};
use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};

/// Pairs of samples in a block, and bytes of a pair.
const PAIRS: u64 = SOUND_BLOCK as u64 / PAIR;
const PAIR: u64 = 4;
const HEADER: usize = 44;

pub struct Sound {
    file: BufWriter<File>,
    pub on: bool,
    /// When the last block ends, in pairs since the machine started, and in the file so far.
    end: u64,
    written: u64,
    begun: bool,
}

fn pairs(time: u64) -> u64 {
    (u128::from(time) * u128::from(SOUND_RATE) / 1_000_000_000) as u64
}

impl Sound {
    pub fn new(path: &str) -> io::Result<Self> {
        let mut file = BufWriter::new(File::create(path)?);
        file.write_all(&[0; HEADER])?;
        Ok(Sound { file, on: false, end: 0, written: 0, begun: false })
    }

    /// The machine starts again, and with it its time.
    pub fn restart(&mut self) {
        (self.on, self.end, self.begun) = (false, 0, false);
    }

    /// How many more blocks can wait.
    pub fn room(&self, time: u64) -> usize {
        let left = self.end.saturating_sub(pairs(time)).div_ceil(PAIRS);
        SOUND_AHEAD.saturating_sub(left as usize)
    }

    pub fn wants(&self, time: u64) -> bool {
        self.on && self.room(time) > 0
    }

    /// When there will be room, if it is on.
    pub fn next_event(&self) -> Option<u64> {
        let at = self.end.saturating_sub((SOUND_AHEAD as u64 - 1) * PAIRS);
        self.on.then(|| (at * 1_000_000_000).div_ceil(SOUND_RATE))
    }

    pub fn play(&mut self, time: u64, samples: &[u8; SOUND_BLOCK]) -> bool {
        if !self.wants(time) {
            return false;
        }
        let start = self.end.max(pairs(time));
        // The file begins with the first sound.
        let silence = if self.begun { start - self.end } else { 0 };
        self.begun = true;
        self.end = start + PAIRS;
        self.written += silence + PAIRS;
        let zeros = io::copy(&mut io::Read::take(io::repeat(0), silence * PAIR), &mut self.file);
        zeros.and_then(|_| self.file.write_all(samples)).is_ok()
    }

    /// Writes the header, which says how long it is.
    pub fn finish(mut self) -> io::Result<()> {
        let bytes = (self.written * PAIR) as u32;
        let rate = SOUND_RATE as u32;
        let mut header = Vec::with_capacity(HEADER);
        header.extend(b"RIFF");
        header.extend((bytes + HEADER as u32 - 8).to_le_bytes());
        header.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        header.extend(rate.to_le_bytes());
        header.extend((rate * PAIR as u32).to_le_bytes());
        header.extend(b"\x04\0\x10\0data");
        header.extend(bytes.to_le_bytes());
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header)?;
        self.file.flush()
    }
}
