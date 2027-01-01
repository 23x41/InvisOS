//! The disk that a PC boots from, which InvisOS sees as disk 3: two places for kernels, a rescue program,
//! and a block that says which of them to start (docs/ISA.md, "Updates"). A new kernel is on trial until
//! InvisOS says that it works. Otherwise the next start takes the old one, and the rescue program puts the
//! old files back.

use crate::BLOCK_SIZE;

/// InvisOS's number for this disk.
pub const DISK: u64 = 3;
/// The state is in the first bytes of this block. Before it is the program that boots.
pub const STATE: u64 = 127;
pub const PLACES: [u64; 2] = [128, 1664];
pub const PLACE_BLOCKS: u64 = 1536;
pub const RESCUE: u64 = 3200;
pub const RESCUE_BLOCKS: u64 = 768;
/// What this machine can do. A release says which machine it needs at least.
pub const MACHINE: u64 = 1;
/// Nanoseconds that a new kernel has to prove itself.
pub const PATIENCE: u64 = 300_000_000_000;
/// The rescue program is started as this one.
pub const RESCUE_NAME: &[u8] = b"/sbin/init";

const MAGIC: [u8; 8] = *b"InvisBt1";
const FIELDS: usize = 7;

/// Values of `State::job`.
pub mod job {
    /// Nothing is going on.
    pub const NONE: u64 = 0;
    /// The rescue program puts the new files in, and then asks for a trial of the other kernel.
    pub const CHANGE: u64 = 1;
    /// The next start is the trial of a new kernel.
    pub const TRIAL: u64 = 2;
    /// The trial has begun. It is over when InvisOS writes another job.
    pub const TRYING: u64 = 3;
    /// The rescue program puts the old files back.
    pub const UNDO: u64 = 4;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub machine: u64,
    /// The kernel to start: 0 or 1.
    pub place: u64,
    pub job: u64,
    /// The bytes of the kernel in each place, and of the rescue program.
    pub kernels: [u64; 2],
    pub rescue: u64,
    /// 1 if the other kernel and its files can be brought back.
    pub undo: u64,
}

impl State {
    /// None if the block holds no state, or one that can't be right.
    pub fn read(block: &[u8; BLOCK_SIZE]) -> Option<Self> {
        if block[..8] != MAGIC {
            return None;
        }
        let field = |n: usize| u64::from_le_bytes(block[8 * n + 8..8 * n + 16].try_into().unwrap());
        let state = State {
            machine: field(0),
            place: field(1),
            job: field(2),
            kernels: [field(3), field(4)],
            rescue: field(5),
            undo: field(6),
        };
        let room = BLOCK_SIZE as u64;
        let right = state.place < 2
            && state.job <= job::UNDO
            && state.kernels.iter().all(|&len| len <= PLACE_BLOCKS * room)
            && state.rescue <= RESCUE_BLOCKS * room;
        right.then_some(state)
    }

    pub fn write(&self, block: &mut [u8; BLOCK_SIZE]) {
        block.fill(0);
        block[..8].copy_from_slice(&MAGIC);
        let fields: [u64; FIELDS] =
            [self.machine, self.place, self.job, self.kernels[0], self.kernels[1], self.rescue, self.undo];
        for (bytes, field) in block[8..].chunks_exact_mut(8).zip(fields) {
            bytes.copy_from_slice(&field.to_le_bytes());
        }
    }

    /// Decides what to start, and notes it. The state must be on the disk before that starts.
    pub fn begin(&mut self) {
        self.machine = MACHINE;
        match self.job {
            job::TRIAL => self.job = job::TRYING,
            job::TRYING => self.go_back(), // it never said that it works
            _ => {}
        }
    }

    /// Takes the other kernel, with its files.
    pub fn go_back(&mut self) {
        self.place ^= 1;
        self.job = job::UNDO;
    }

    /// The first block and the length of the kernel to start
    pub fn kernel(&self) -> (u64, usize) {
        (PLACES[self.place as usize], self.kernels[self.place as usize] as usize)
    }

    /// The length of the rescue program, if it is to run instead of init
    pub fn rescue(&self) -> Option<usize> {
        matches!(self.job, job::CHANGE | job::UNDO).then_some(self.rescue as usize)
    }

    pub fn on_trial(&self) -> bool {
        self.job == job::TRYING
    }

    /// May InvisOS write this block? Not the program that boots, and not the kernel that runs.
    pub fn may_write(&self, block: u64) -> bool {
        let own = PLACES[self.place as usize];
        block >= STATE && !(own..own + PLACE_BLOCKS).contains(&block)
    }
}

/// Does InvisOS end the trial by writing this to the state's block?
pub fn ends_trial(block: u64, data: &[u8; BLOCK_SIZE]) -> bool {
    block == STATE && State::read(data).is_some_and(|state| !state.on_trial())
}
