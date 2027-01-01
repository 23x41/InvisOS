//! The InvisOS virtual machine core: decode, execute, memory and traps.
//!
//! It does not depend on an operating system; devices and the clock are reached
//! through [`Devices`]. Instruction behaviour, page tables, context blocks and
//! control registers are described in `docs/ISA.md`.
#![no_std]

mod cache;
mod draw;
mod float;
pub mod guest;
pub mod starter;
mod triangles;
pub use cache::Cache;
pub use draw::Screen;

use core::fmt;
use invis_isa::{DecodeError, Instruction, KERNEL_BASE, LoadError, PAGE_SIZE, decode, op, opcode};

/// Bytes of memory the host tools give a program.
pub const MEMORY_SIZE: usize = 256 * 1024 * 1024;

pub const ZERO: u64 = 1;
pub const CARRY: u64 = 2;
pub const SIGN: u64 = 4;
pub const OVERFLOW: u64 = 8;

pub const KERNEL_RING: u64 = 0;
pub const USER_RING: u64 = 3;

/// Page table entry bits. Bits 12-47 hold the frame's physical address.
pub mod page {
    pub const PRESENT: u64 = 1;
    pub const WRITE: u64 = 2;
    pub const EXECUTE: u64 = 4;
    pub const USER: u64 = 8;
    /// Bits 9-11 belong to the kernel; the VM keeps them and never looks at them.
    pub const KERNEL_BITS: u64 = 0xe00;
    pub const FRAME: u64 = 0x0000_ffff_ffff_f000;
    /// The bits that MAP_PAGE and SET_PERMISSIONS take from their permissions.
    pub const PERMISSIONS: u64 = WRITE | EXECUTE | USER | KERNEL_BITS;
}

/// Control registers, for GET_CONTROL and SET_CONTROL.
pub mod control {
    /// The context block that a trap or interrupt saves the program to.
    pub const CONTEXT: usize = 0;
    /// The stack pointer the kernel starts with after a trap or interrupt.
    pub const KERNEL_STACK: usize = 1;
    /// Why the kernel was entered: a trap cause, or INTERRUPT + the interrupt number.
    pub const CAUSE: usize = 2;
    /// The address a memory fault was about.
    pub const FAULT_ADDRESS: usize = 3;
    /// What the faulting access was: 0 read, 1 write, 2 execute. 3 is a drawing command that
    /// makes no sense.
    pub const FAULT_ACCESS: usize = 4;
    /// The physical address of the current page table; 0 means none.
    pub const PAGE_TABLE: usize = 5;
    /// Interrupts waiting to be handled, one bit each.
    pub const PENDING: usize = 6;
    /// What the last disk transfer is doing: a value from [`super::disk`].
    pub const DISK: usize = 7;
    /// How many bytes of the last list of drawing commands were done.
    pub const DRAWN: usize = 8;
    pub const COUNT: usize = 9;
}

/// Byte offsets in a context block. Every field is 8 bytes.
pub mod context {
    pub const REGISTERS: u64 = 0;
    pub const SP: u64 = 256;
    pub const PC: u64 = 264;
    pub const FLAGS: u64 = 272;
    pub const RING: u64 = 280;
    pub const PAGE_TABLE: u64 = 288;
    pub const ID: u64 = 296;
    pub const PRIORITY: u64 = 304;
    pub const SIGNALS: u64 = 312;
    pub const ENDED: u64 = 320;
    pub const STATUS: u64 = 328;
    pub const SIZE: u64 = 336;
}

/// Why the kernel was entered.
pub mod cause {
    pub const ILLEGAL: u64 = 0;
    pub const DIVIDE: u64 = 1;
    pub const BREAKPOINT: u64 = 2;
    pub const MEMORY: u64 = 3;
    pub const PRIVILEGED: u64 = 4;
    pub const DEVICE: u64 = 5;
    pub const UNIMPLEMENTED: u64 = 6;
    pub const SYSCALL: u64 = 7;
    /// Trap causes are below this.
    pub const COUNT: u64 = 8;
    /// Interrupt N enters the kernel with cause INTERRUPT + N.
    pub const INTERRUPT: u64 = 16;
}

/// Interrupt numbers.
pub const IRQ_COUNT: u64 = 16;
pub const TIMER_IRQ: u64 = 0;
/// Raised while the console has input waiting, or has just reached its end.
pub const CONSOLE_IRQ: u64 = 1;
/// Raised once when a disk transfer ends.
pub const DISK_IRQ: u64 = 2;
/// A network frame has arrived.
pub const NETWORK_IRQ: u64 = 3;
/// The pointer has moved, or a button of it.
pub const POINTER_IRQ: u64 = 4;
/// The sound card is on and has room for more.
pub const SOUND_IRQ: u64 = 5;

/// The longest network frame: an Ethernet header and 1500 bytes.
pub const FRAME_SIZE: usize = 1514;

/// Sound is 48000 times a second a sample for the left and one for the right, 16 bits each and
/// signed, and goes to the card in blocks of 1024 of those pairs.
pub const SOUND_RATE: u64 = 48_000;
pub const SOUND_BLOCK: usize = 4096;
/// Blocks that can wait in the card, with the one it is playing.
pub const SOUND_AHEAD: usize = 3;

/// Device registers, for IN and OUT.
pub mod device {
    /// Read: the next input byte, waiting for one if need be; all ones at the end
    /// of input. Write: the low byte goes to the console.
    pub const CONSOLE: u64 = 0;
    /// Read only: what the console has for reading now.
    pub const CONSOLE_STATUS: u64 = 1;
    /// Read only: seconds since 1970, from the host's clock. A deterministic host
    /// always gives the same.
    pub const REAL_TIME: u64 = 2;
    /// Read only: 64 random bits. A deterministic host gives the same row of numbers.
    pub const RANDOM: u64 = 3;
    /// Read: the network card's address as a number, 0 if there is no card. Write: 1 turns
    /// the card on and 0 off, as it is at first; frames that come while it is off are lost.
    /// Any other number is one more address whose frames the card takes, until it is turned off.
    pub const NET_ADDRESS: u64 = 4;
    /// Read only: the length of the next frame that has arrived, 0 if there is none.
    pub const NET_LENGTH: u64 = 5;
    /// Read only: the console's rows times 65536, plus its columns; 0 if nobody knows.
    pub const CONSOLE_SIZE: u64 = 6;
    /// Read: the screen's height times 65536, plus its width, in pixels; 0 if there is none.
    /// Write: 1 shows what is drawn, black at first, and 0 the console's text again.
    pub const SCREEN: u64 = 7;
    /// Read: what the pointer did next, 0 if nothing; see [`pointer`](super::pointer). Write: 1 to
    /// be told of keys here too, see [`key`](super::key), and 0 not to be, as after a write to SCREEN.
    pub const POINTER: u64 = 8;
    /// Read: how many guests this host can run at the same time, 0 if none; see
    /// [`guest`](super::guest). Write: 0 ends them all, and the keyboard is the console's again.
    pub const GUESTS: u64 = 9;
    /// Read: 0 if there is no sound card, otherwise 1 plus the number of blocks it has room for.
    /// Write: 1 turns it on, and 0 off, as it is at first; what waits in it is thrown away.
    pub const SOUND: u64 = 10;
    /// Read only: register DISK_SIZE + N is how many blocks disk N has, 0 if there
    /// is no such disk.
    pub const DISK_SIZE: u64 = 16;
    pub const DISKS: u64 = 4;
    /// Console status values.
    pub const NOTHING: u64 = 0;
    pub const BYTE: u64 = 1;
    pub const END: u64 = 2;
}

/// What a message of the pointer looks like: POINTER_MESSAGE is always in it, the buttons
/// that are down now are in bits 0-2 (left, right, middle), and the lowest bits of how far it went
/// are from these bits on.
pub fn pointer(buttons: u8, right: i16, down: i16, wheel: i8) -> u64 {
    let signed = |n: i16, at: u32| u64::from(n as u16) << at;
    let wheel = u64::from(wheel as u8) << 48;
    u64::from(buttons & 7) | POINTER_MESSAGE | signed(right, 16) | signed(down, 32) | wheel
}
pub const POINTER_MESSAGE: u64 = 1 << 8;

/// The message of a key, among those of the pointer: KEY_MESSAGE is always in it, bit 0 says
/// whether the key is down now, and bits 16-23 which one it is: its code in the PC's set 1, plus 128
/// for those that send 0xe0 first.
pub fn key(number: u8, down: bool) -> u64 {
    KEY_MESSAGE | u64::from(down) | u64::from(number) << 16
}
pub const KEY_MESSAGE: u64 = 1 << 9;

/// What DMA_SETUP can give a memory area to.
pub mod dma {
    /// The network card sends the frame there.
    pub const NET_SEND: u64 = 1;
    /// The network card puts the next frame there, and drops what doesn't fit.
    pub const NET_RECEIVE: u64 = 2;
    /// The display runs the list of commands there, which is an address of the user program.
    pub const DRAW: u64 = 3;
    /// The same, but none of the commands can read or change the screen.
    pub const DRAW_PICTURES: u64 = 4;
    /// The host does what the block there says about a guest. This too is an address of the user
    /// program.
    pub const GUEST: u64 = 5;
    /// The sound card plays the block there, after those that wait.
    pub const SOUND: u64 = 6;
}

/// Values of the disk control register.
pub mod disk {
    pub const IDLE: u64 = 0;
    pub const BUSY: u64 = 1;
    pub const DONE: u64 = 2;
    pub const FAILED: u64 = 3;
}

/// Bytes in a disk block.
pub const BLOCK_SIZE: usize = 4096;

/// Boot information that [`Vm::boot`] writes for the kernel: byte offsets of
/// 8-byte fields. Register r1 holds its physical address.
pub mod boot {
    /// Bytes of physical memory.
    pub const MEMORY_SIZE: u64 = 0;
    /// The first physical address that nothing was loaded into, page aligned.
    pub const FREE: u64 = 8;
    /// How many modules follow.
    pub const MODULES: u64 = 16;
    /// For each module, ENTRY_SIZE bytes: the physical address and length of its
    /// text, then of its name. A module given without a name has length 0.
    pub const LIST: u64 = 24;
    pub const ENTRY_SIZE: u64 = 32;
}

/// Longest instruction: two opcode groups and four 15-group numbers.
const MAX_INSTRUCTION: usize = 64;
/// Nanoseconds each instruction takes in deterministic mode, as on a 10 MHz machine.
pub const DETERMINISTIC_STEP: u64 = 100;
/// Nanoseconds a disk transfer takes in deterministic mode. Otherwise it takes as
/// long as the host does.
pub const DISK_TIME: u64 = 100_000;
/// Instructions between two looks at the clock and the devices, unless deterministic.
const STEPS: u32 = 64;
/// LOG passes on at most this many bytes.
pub const LOG_LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read = 0,
    Write = 1,
    Execute = 2,
}

/// A boot module: a file's text, and the name the kernel knows it by (may be empty).
#[derive(Clone, Copy, Debug, Default)]
pub struct Module<'a> {
    pub name: &'a [u8],
    pub text: &'a [u8],
}

/// Something worth a line in a trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The kernel was entered from a user program that was at `pc`.
    Enter { cause: u64, pc: u64 },
    /// A user program starts or resumes at `pc`.
    Leave { pc: u64, page_table: u64 },
}

/// Devices, the clock and the host. `None` from `read` or `write` means there is
/// no such device register.
pub trait Devices {
    fn read(&mut self, register: u64) -> Option<u64>;
    fn write(&mut self, register: u64, value: u64) -> Option<()>;
    /// Nanoseconds since the machine started, by a real clock. Not used in
    /// deterministic mode.
    fn now(&mut self) -> u64 {
        0
    }
    /// Device interrupts that are raised at this time, one bit per interrupt number. They
    /// stay pending until the kernel acknowledges them, and are raised again while
    /// the device still wants attention.
    fn interrupts(&mut self, _time: u64) -> u64 {
        0
    }
    /// In deterministic mode: when a device will raise an interrupt by itself, if that is known.
    fn next_event(&mut self) -> Option<u64> {
        None
    }
    /// The machine has nothing to do until `until` (by `now`), or ever if `None`.
    /// Returns true as soon as a device interrupt is raised. Without a real clock
    /// it must not wait for time, only for input.
    fn idle(&mut self, _until: Option<u64>) -> bool {
        false
    }
    /// Fills `data` from a disk block. `None` if there is no such block; otherwise
    /// whether it worked.
    fn read_block(&mut self, _disk: u64, _block: u64, _data: &mut [u8; BLOCK_SIZE]) -> Option<bool> {
        None
    }
    /// Stores `data` in a disk block, as `read_block`.
    fn write_block(&mut self, _disk: u64, _block: u64, _data: &[u8; BLOCK_SIZE]) -> Option<bool> {
        None
    }
    /// Sends a frame on the network. Whether there is a card; frames may always get lost.
    fn send_frame(&mut self, _frame: &[u8]) -> bool {
        false
    }
    /// Takes the next frame that has arrived, as much as fits in `frame`, and returns
    /// its length; `None` if there is none.
    fn receive_frame(&mut self, _frame: &mut [u8; FRAME_SIZE]) -> Option<usize> {
        None
    }
    /// The screen to draw on, if there is one.
    fn screen(&mut self) -> Option<Screen<'_>> {
        None
    }
    /// Plays a block after those that wait. False if the card is off or full, or there is none.
    fn play(&mut self, _samples: &[u8; SOUND_BLOCK]) -> bool {
        false
    }
    /// Does what a block about a guest says, and answers in it; see [`guest`]. `data` holds the
    /// bytes that belong to it, before and after. False if it makes no sense, or there are no guests.
    fn guest(&mut self, _fields: &mut guest::Fields, _data: &mut [u8; guest::DATA]) -> bool {
        false
    }
    /// A message from LOG.
    fn log(&mut self, _message: &[u8]) {}
    /// Something for a trace, at a time in nanoseconds.
    fn event(&mut self, _time: u64, _event: Event) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap {
    IllegalInstruction,
    DivideByZero,
    /// The BREAK instruction.
    Breakpoint,
    /// A bad or forbidden access to this address.
    MemoryFault(u64, Access),
    /// A privileged instruction in user mode.
    Privileged(&'static str),
    DeviceFault(u64),
    /// A valid opcode that this VM does not support yet.
    Unimplemented(&'static str),
    /// SYSCALL in kernel mode, or with no handler.
    Syscall,
    /// REBOOT: whoever runs the machine should boot it again.
    Reboot,
    /// PANIC, with the address and length of its message.
    Panic(u64, u64),
    /// WAIT_IRQ when no interrupt can ever come.
    Deadlock,
}

impl Trap {
    /// The cause a trap handler sees, or `None` if this always stops the machine.
    pub fn cause(&self) -> Option<u64> {
        match self {
            Trap::IllegalInstruction => Some(cause::ILLEGAL),
            Trap::DivideByZero => Some(cause::DIVIDE),
            Trap::Breakpoint => Some(cause::BREAKPOINT),
            Trap::MemoryFault(..) => Some(cause::MEMORY),
            Trap::Privileged(_) => Some(cause::PRIVILEGED),
            Trap::DeviceFault(_) => Some(cause::DEVICE),
            Trap::Unimplemented(_) => Some(cause::UNIMPLEMENTED),
            Trap::Syscall => Some(cause::SYSCALL),
            Trap::Panic(..) | Trap::Reboot | Trap::Deadlock => None,
        }
    }
}

impl fmt::Display for Trap {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Trap::IllegalInstruction => write!(f, "illegal instruction"),
            Trap::DivideByZero => write!(f, "division by zero"),
            Trap::Breakpoint => write!(f, "breakpoint"),
            Trap::MemoryFault(at, _) => write!(f, "memory fault at address {at:#x}"),
            Trap::Privileged(name) => write!(f, "{name} is privileged"),
            Trap::DeviceFault(register) => write!(f, "no device register {register:#x}"),
            Trap::Unimplemented(name) => write!(f, "{name} is not implemented yet"),
            Trap::Syscall => write!(f, "SYSCALL with no handler"),
            Trap::Panic(..) => write!(f, "kernel panic"),
            Trap::Reboot => write!(f, "reboot"),
            Trap::Deadlock => write!(f, "WAIT_IRQ with no interrupt to wait for"),
        }
    }
}

pub struct Vm<'m> {
    pub registers: [u64; 32],
    pub sp: u64,
    pub pc: u64,
    pub flags: u64,
    pub memory: &'m mut [u8],
    /// KERNEL_RING or USER_RING.
    pub ring: u64,
    pub control: [u64; control::COUNT],
    /// Handler addresses by trap cause; 0 means none.
    pub trap_handlers: [u64; cause::COUNT as usize],
    /// Handler addresses by interrupt number; 0 means none.
    pub irq_handlers: [u64; IRQ_COUNT as usize],
    pub interrupts_enabled: bool,
    /// When the timer fires, if it is set.
    pub timer: Option<u64>,
    /// When the disk transfer that is under way ends, and how.
    pub transfer: Option<(u64, u64)>,
    /// Nanoseconds since the start. In deterministic mode each instruction takes
    /// DETERMINISTIC_STEP.
    pub time: u64,
    pub deterministic: bool,
    /// Instructions until the next look at the clock and the devices.
    steps: u32,
    cache: &'m mut Cache,
}

/// Physical address of the 8-byte entry in `table` that maps `va` at a level.
fn entry_address(table: u64, va: u64, shift: u32) -> u64 {
    (table & page::FRAME) + ((va >> shift) & 511) * 8
}

impl<'m> Vm<'m> {
    /// Starts at address 0 in kernel mode, deterministic, with the stack at the
    /// top of memory. `cache` only makes it faster; what was in it is forgotten.
    pub fn new(memory: &'m mut [u8], cache: &'m mut Cache) -> Self {
        cache.clear(memory.len());
        let mut vm = Vm {
            registers: [0; 32],
            sp: 0,
            pc: 0,
            flags: 0,
            memory,
            ring: KERNEL_RING,
            control: [0; control::COUNT],
            trap_handlers: [0; cause::COUNT as usize],
            irq_handlers: [0; IRQ_COUNT as usize],
            interrupts_enabled: false,
            timer: None,
            transfer: None,
            time: 0,
            deterministic: true,
            steps: 1,
            cache,
        };
        vm.reset(0);
        vm
    }

    /// Puts everything but memory and the clock mode back to its starting state.
    pub fn reset(&mut self, entry: u64) {
        self.registers = [0; 32];
        self.sp = self.memory.len() as u64;
        self.pc = entry;
        self.flags = 0;
        self.ring = KERNEL_RING;
        self.control = [0; control::COUNT];
        self.trap_handlers = [0; cause::COUNT as usize];
        self.irq_handlers = [0; IRQ_COUNT as usize];
        self.interrupts_enabled = false;
        self.timer = None;
        self.transfer = None;
        self.time = 0;
    }

    /// Clears memory, loads a program and places each module's text and name after
    /// it, then writes the boot information and resets. r1 holds the boot
    /// information's physical address.
    pub fn boot(&mut self, program: &str, modules: &[Module]) -> Result<(), LoadError> {
        let align = |at: u64| at.div_ceil(PAGE_SIZE) * PAGE_SIZE;
        self.memory.fill(0);
        self.cache.clear(self.memory.len());
        let loaded = invis_isa::load_program(program, self.memory)?;
        let info = align(loaded.end as u64);
        let mut at = align(info + boot::LIST + boot::ENTRY_SIZE * modules.len() as u64);
        for (i, module) in modules.iter().enumerate() {
            let entry = info + boot::LIST + boot::ENTRY_SIZE * i as u64;
            for (j, bytes) in [module.text, module.name].into_iter().enumerate() {
                let start = usize::try_from(at).map_err(|_| LoadError::TooLarge)?;
                let room = self.memory.get_mut(start..start + bytes.len());
                room.ok_or(LoadError::TooLarge)?.copy_from_slice(bytes);
                self.put_physical(entry + 16 * j as u64, at)?;
                self.put_physical(entry + 16 * j as u64 + 8, bytes.len() as u64)?;
                at += bytes.len() as u64;
            }
            at = align(at);
        }
        for (offset, value) in [
            (boot::MEMORY_SIZE, self.memory.len() as u64),
            (boot::FREE, at),
            (boot::MODULES, modules.len() as u64),
        ] {
            self.put_physical(info + offset, value)?;
        }
        self.reset(loaded.entry);
        self.registers[1] = info;
        Ok(())
    }

    fn put_physical(&mut self, at: u64, value: u64) -> Result<(), LoadError> {
        let at = usize::try_from(at).map_err(|_| LoadError::TooLarge)?;
        let room = self.memory.get_mut(at..at + 8).ok_or(LoadError::TooLarge)?;
        room.copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    /// Runs until HALT and returns its status. On a trap that stops the machine,
    /// `pc` is the instruction that caused it.
    pub fn run(&mut self, devices: &mut impl Devices) -> Result<u64, Trap> {
        loop {
            if let Some(status) = self.step(devices)? {
                return Ok(status);
            }
        }
    }

    // ---- Memory ----

    fn physical_u64(&self, at: u64) -> Option<u64> {
        let at = usize::try_from(at).ok()?;
        let bytes = self.memory.get(at..at.checked_add(8)?)?;
        Some(u64::from_le_bytes(bytes.try_into().unwrap()))
    }

    /// Physical address of the last-level entry for `va` in `table`, or `None` if a
    /// table level is missing. A table outside memory is a fault at its address.
    fn leaf_entry(&self, table: u64, va: u64) -> Result<Option<u64>, Trap> {
        let mut table = table;
        for shift in [39, 30, 21] {
            let at = entry_address(table, va, shift);
            let entry = self.physical_u64(at).ok_or(Trap::MemoryFault(at, Access::Read))?;
            if entry & page::PRESENT == 0 {
                return Ok(None);
            }
            table = entry;
        }
        let at = entry_address(table, va, 12);
        self.physical_u64(at).ok_or(Trap::MemoryFault(at, Access::Read))?;
        Ok(Some(at))
    }

    /// The physical address for `va`, as code in `ring` sees it.
    fn translate(&self, va: u64, access: Access, ring: u64) -> Result<usize, Trap> {
        let fault = Trap::MemoryFault(va, access);
        let len = self.memory.len() as u64;
        let physical = if va >> 48 != 0 {
            return Err(fault);
        } else if va >= KERNEL_BASE {
            if ring != KERNEL_RING {
                return Err(fault);
            }
            va - KERNEL_BASE
        } else if self.control[control::PAGE_TABLE] == 0 {
            if ring != KERNEL_RING {
                return Err(fault);
            }
            va
        } else {
            let table = self.control[control::PAGE_TABLE];
            let at = self.leaf_entry(table, va).ok().flatten().ok_or(fault)?;
            let entry = self.physical_u64(at).ok_or(fault)?;
            let needed = page::PRESENT
                | if ring == KERNEL_RING { 0 } else { page::USER }
                | match access {
                    Access::Read => 0,
                    Access::Write => page::WRITE,
                    Access::Execute => page::EXECUTE,
                };
            if entry & needed != needed {
                return Err(fault);
            }
            entry & page::FRAME | va % PAGE_SIZE
        };
        if physical < len { Ok(physical as usize) } else { Err(fault) }
    }

    /// Physical addresses of `len` bytes from `va`, all checked before any is used.
    fn span(&self, va: u64, len: usize, access: Access) -> Result<[usize; 8], Trap> {
        let mut out = [0; 8];
        for i in 0..len {
            let at = va.wrapping_add(i as u64);
            out[i] = if i > 0 && at % PAGE_SIZE != 0 && out[i - 1] + 1 < self.memory.len() {
                out[i - 1] + 1
            } else {
                self.translate(at, access, self.ring)?
            };
        }
        Ok(out)
    }

    /// The same as `translate` for the current ring, from the cache if it is there.
    #[inline(always)]
    fn place(&mut self, va: u64, access: Access) -> Result<usize, Trap> {
        match self.cache.place(va, access, self.ring) {
            Some(physical) => Ok(physical),
            None => self.find_place(va, access),
        }
    }

    #[cold]
    #[inline(never)]
    fn find_place(&mut self, va: u64, access: Access) -> Result<usize, Trap> {
        let physical = self.translate(va, access, self.ring)?;
        let frame = physical - (va % PAGE_SIZE) as usize;
        if frame + PAGE_SIZE as usize <= self.memory.len() {
            self.cache.remember_place(va, access, self.ring, frame);
            let mut table = self.control[control::PAGE_TABLE];
            if va < KERNEL_BASE && table != 0 {
                for shift in [39, 30, 21, 12] {
                    let at = entry_address(table, va, shift);
                    self.cache.mark_table(at as usize);
                    table = self.physical_u64(at).unwrap_or(0);
                }
            }
        }
        Ok(physical)
    }

    #[inline(always)]
    fn load(&mut self, at: u64, len: usize) -> Result<u64, Trap> {
        if at % PAGE_SIZE + len as u64 <= PAGE_SIZE {
            let physical = self.place(at, Access::Read)?;
            if let Some(from) = self.memory.get(physical..physical + len) {
                let mut bytes = [0; 8];
                bytes[..len].copy_from_slice(from);
                return Ok(u64::from_le_bytes(bytes));
            }
        }
        self.load_apart(at, len)
    }

    /// Loads what may be on two pages.
    #[cold]
    #[inline(never)]
    fn load_apart(&self, at: u64, len: usize) -> Result<u64, Trap> {
        let span = self.span(at, len, Access::Read)?;
        let mut bytes = [0; 8];
        for i in 0..len {
            bytes[i] = self.memory[span[i]];
        }
        Ok(u64::from_le_bytes(bytes))
    }

    #[inline(always)]
    fn store(&mut self, at: u64, len: usize, value: u64) -> Result<(), Trap> {
        if at % PAGE_SIZE + len as u64 <= PAGE_SIZE {
            let physical = self.place(at, Access::Write)?;
            if let Some(to) = self.memory.get_mut(physical..physical + len) {
                to.copy_from_slice(&value.to_le_bytes()[..len]);
                self.cache.changed(physical, len);
                return Ok(());
            }
        }
        self.store_apart(at, len, value)
    }

    #[cold]
    #[inline(never)]
    fn store_apart(&mut self, at: u64, len: usize, value: u64) -> Result<(), Trap> {
        let span = self.span(at, len, Access::Write)?;
        for (i, byte) in value.to_le_bytes()[..len].iter().enumerate() {
            self.memory[span[i]] = *byte;
            self.cache.changed(span[i], 1);
        }
        Ok(())
    }

    /// Writes a page table entry.
    fn store_entry(&mut self, at: u64, entry: u64) {
        self.memory[at as usize..at as usize + 8].copy_from_slice(&entry.to_le_bytes());
        self.cache.changed(at as usize, 8);
    }

    /// Fills `data` from memory, a page at a time.
    fn load_bytes(&mut self, at: u64, data: &mut [u8]) -> Result<(), Trap> {
        let mut done = 0;
        while done < data.len() {
            let va = at.wrapping_add(done as u64);
            let physical = self.place(va, Access::Read)?;
            let count = ((PAGE_SIZE - va % PAGE_SIZE) as usize)
                .min(data.len() - done)
                .min(self.memory.len() - physical);
            data[done..done + count].copy_from_slice(&self.memory[physical..physical + count]);
            done += count;
        }
        Ok(())
    }

    /// Stores `data`, a page at a time. What comes before a fault is stored.
    fn store_bytes(&mut self, at: u64, data: &[u8]) -> Result<(), Trap> {
        let mut done = 0;
        while done < data.len() {
            let va = at.wrapping_add(done as u64);
            let physical = self.place(va, Access::Write)?;
            let count = ((PAGE_SIZE - va % PAGE_SIZE) as usize)
                .min(data.len() - done)
                .min(self.memory.len() - physical);
            self.memory[physical..physical + count].copy_from_slice(&data[done..done + count]);
            self.cache.changed(physical, count);
            done += count;
        }
        Ok(())
    }

    /// Reads a byte as the kernel sees memory now, for debuggers and messages.
    pub fn peek(&self, at: u64) -> Option<u8> {
        let physical = self.translate(at, Access::Read, KERNEL_RING).ok()?;
        Some(self.memory[physical])
    }

    /// Decodes the instruction at `at`, as code in the current ring sees memory.
    fn fetch_in(&self, at: u64, ring: u64) -> Result<Instruction, Trap> {
        let mut buffer = [0; MAX_INSTRUCTION];
        let mut len = 0;
        loop {
            let va = at.wrapping_add(len as u64);
            let physical = self.translate(va, Access::Execute, ring)?;
            let in_page = (PAGE_SIZE - va % PAGE_SIZE) as usize;
            let count = in_page.min(self.memory.len() - physical).min(MAX_INSTRUCTION - len);
            buffer[len..len + count].copy_from_slice(&self.memory[physical..physical + count]);
            len += count;
            match decode(&buffer[..len]) {
                Ok(ins) => return Ok(ins),
                Err(DecodeError::OutOfBounds) if len < MAX_INSTRUCTION => {}
                Err(_) => return Err(Trap::IllegalInstruction),
            }
        }
    }

    /// Where the cache has the instruction at `pc`.
    #[inline(always)]
    fn next_instruction(&mut self) -> Result<usize, Trap> {
        let physical = self.place(self.pc, Access::Execute)?;
        match self.cache.find_instruction(physical) {
            Some(slot) => Ok(slot),
            None => self.decode_next(physical),
        }
    }

    #[cold]
    #[inline(never)]
    fn decode_next(&mut self, physical: usize) -> Result<usize, Trap> {
        let ins = self.fetch_in(self.pc, self.ring)?;
        // One that goes on in the next page depends on two translations, so it isn't kept.
        let keep = self.pc % PAGE_SIZE + ins.len as u64 <= PAGE_SIZE;
        Ok(self.cache.remember_instruction(physical, &ins, keep))
    }

    /// The instruction at `at`, for debuggers. Kernel view; no execute permission needed.
    pub fn instruction_at(&self, at: u64) -> Option<Instruction> {
        let mut buffer = [0; MAX_INSTRUCTION];
        let mut len = 0;
        while len < MAX_INSTRUCTION {
            match self.peek(at.wrapping_add(len as u64)) {
                Some(byte) => buffer[len] = byte,
                None => break,
            }
            len += 1;
        }
        decode(&buffer[..len]).ok()
    }

    fn push(&mut self, value: u64) -> Result<(), Trap> {
        let sp = self.sp.wrapping_sub(8);
        self.store(sp, 8, value)?;
        self.sp = sp;
        Ok(())
    }

    fn pop(&mut self) -> Result<u64, Trap> {
        let value = self.load(self.sp, 8)?;
        self.sp += 8;
        Ok(value)
    }

    /// Copies `len` bytes in kernel mode, page by page.
    fn copy(&mut self, to: u64, from: u64, len: u64) -> Result<(), Trap> {
        let mut page = [0; PAGE_SIZE as usize];
        let mut done = 0;
        while done < len {
            let count = (len - done).min(PAGE_SIZE) as usize;
            self.load_bytes(from.wrapping_add(done), &mut page[..count])?;
            self.store_bytes(to.wrapping_add(done), &page[..count])?;
            done += count as u64;
        }
        Ok(())
    }

    fn set_page_table(&mut self, table: u64) {
        if self.control[control::PAGE_TABLE] != table {
            self.control[control::PAGE_TABLE] = table;
            self.cache.forget_places();
        }
    }

    // ---- Flags ----

    fn flag(&self, flag: u64) -> bool {
        self.flags & flag != 0
    }

    fn set_flags(&mut self, result: u64, carry: bool, overflow: bool) {
        self.flags = u64::from(result == 0) * ZERO
            | u64::from(carry) * CARRY
            | u64::from((result as i64) < 0) * SIGN
            | u64::from(overflow) * OVERFLOW;
    }

    /// Sets the zero flag for success, clears it for failure, and keeps the others.
    fn succeed(&mut self, success: bool) {
        self.flags = self.flags & !ZERO | u64::from(success) * ZERO;
    }

    fn add(&mut self, a: u64, b: u64, carry: bool) -> u64 {
        let (sum, c1) = a.overflowing_add(b);
        let (sum, c2) = sum.overflowing_add(carry.into());
        self.set_flags(sum, c1 || c2, ((a ^ sum) & (b ^ sum)) >> 63 != 0);
        sum
    }

    fn sub(&mut self, a: u64, b: u64, borrow: bool) -> u64 {
        let (diff, b1) = a.overflowing_sub(b);
        let (diff, b2) = diff.overflowing_sub(borrow.into());
        self.set_flags(diff, b1 || b2, ((a ^ b) & (a ^ diff)) >> 63 != 0);
        diff
    }

    fn logic(&mut self, result: u64) -> u64 {
        self.set_flags(result, false, false);
        result
    }

    // ---- Traps, interrupts and context blocks ----

    fn clock(&mut self, devices: &mut impl Devices) -> u64 {
        if !self.deterministic {
            self.time = devices.now();
        }
        self.time
    }

    fn save_context(&mut self, block: u64, pc: u64, ring: u64) -> Result<(), Trap> {
        for (i, value) in self.registers.into_iter().enumerate() {
            self.store(block + context::REGISTERS + 8 * i as u64, 8, value)?;
        }
        let table = self.control[control::PAGE_TABLE];
        for (offset, value) in [
            (context::SP, self.sp),
            (context::PC, pc),
            (context::FLAGS, self.flags),
            (context::RING, ring),
            (context::PAGE_TABLE, table),
        ] {
            self.store(block + offset, 8, value)?;
        }
        Ok(())
    }

    /// Saves the user program to the current context block and starts the handler
    /// on the kernel stack.
    fn enter(&mut self, cause: u64, handler: u64, devices: &mut impl Devices) -> Result<(), Trap> {
        let pc = self.pc;
        self.ring = KERNEL_RING;
        self.save_context(self.control[control::CONTEXT], pc, USER_RING)?;
        self.sp = self.control[control::KERNEL_STACK];
        self.pc = handler;
        self.control[control::CAUSE] = cause;
        devices.event(self.time, Event::Enter { cause, pc });
        Ok(())
    }

    /// Passes a trap to its handler if a user program caused it and there is one;
    /// otherwise the machine stops.
    fn handle(&mut self, trap: Trap, devices: &mut impl Devices) -> Result<(), Trap> {
        let handler = trap.cause().map_or(0, |c| self.trap_handlers[c as usize]);
        if self.ring != USER_RING || handler == 0 {
            return Err(trap);
        }
        if let Trap::MemoryFault(at, access) = trap {
            self.control[control::FAULT_ADDRESS] = at;
            self.control[control::FAULT_ACCESS] = access as u64;
        }
        self.enter(trap.cause().unwrap(), handler, devices)
    }

    /// Fills in a context block for a user program that has not run yet.
    fn spawn(&mut self, block: u64, entry: u64, stack: u64, table: u64) -> Result<(), Trap> {
        for i in 0..32 {
            self.store(block + context::REGISTERS + 8 * i, 8, 0)?;
        }
        for (offset, value) in [
            (context::SP, stack),
            (context::PC, entry),
            (context::FLAGS, 0),
            (context::RING, USER_RING),
            (context::PAGE_TABLE, table),
            (context::SIGNALS, 0),
            (context::ENDED, 0),
            (context::STATUS, 0),
        ] {
            self.store(block + offset, 8, value)?;
        }
        Ok(())
    }

    /// Loads everything from a context block. Returns where to continue.
    fn restore(&mut self, block: u64, devices: &mut impl Devices) -> Result<u64, Trap> {
        let mut registers = [0; 32];
        for (i, register) in registers.iter_mut().enumerate() {
            *register = self.load(block + context::REGISTERS + 8 * i as u64, 8)?;
        }
        let ring = self.load(block + context::RING, 8)?;
        if ring != KERNEL_RING && ring != USER_RING {
            return Err(Trap::IllegalInstruction);
        }
        let sp = self.load(block + context::SP, 8)?;
        let pc = self.load(block + context::PC, 8)?;
        let flags = self.load(block + context::FLAGS, 8)?;
        let table = self.load(block + context::PAGE_TABLE, 8)?;
        (self.registers, self.sp, self.flags, self.ring) = (registers, sp, flags, ring);
        self.set_page_table(table);
        self.control[control::CONTEXT] = block;
        if ring == USER_RING {
            devices.event(self.time, Event::Leave { pc, page_table: table });
        }
        Ok(pc)
    }

    /// Raises the interrupts of the timer and the disk if their time has come.
    fn expire(&mut self, now: u64) {
        if self.timer.is_some_and(|at| now >= at) {
            self.timer = None;
            self.control[control::PENDING] |= 1 << TIMER_IRQ;
        }
        if let Some((at, result)) = self.transfer {
            if now >= at {
                self.transfer = None;
                self.control[control::DISK] = result;
                self.control[control::PENDING] |= 1 << DISK_IRQ;
            }
        }
    }

    /// Starts a disk transfer. Returns false if one is under way, or there is no
    /// such block. The data moves at once; the interrupt that ends it comes later.
    fn disk_transfer(
        &mut self,
        write: bool,
        [disk, block, at]: [u64; 3],
        devices: &mut impl Devices,
    ) -> Result<bool, Trap> {
        if self.transfer.is_some() {
            return Ok(false);
        }
        let mut data = [0; BLOCK_SIZE];
        let worked = if write {
            self.load_bytes(at, &mut data)?;
            devices.write_block(disk, block, &data)
        } else {
            let worked = devices.read_block(disk, block, &mut data);
            if worked == Some(true) {
                self.store_bytes(at, &data)?;
            }
            worked
        };
        let Some(worked) = worked else { return Ok(false) };
        let takes = if self.deterministic { DISK_TIME } else { 0 };
        let result = if worked { disk::DONE } else { disk::FAILED };
        self.transfer = Some((self.clock(devices) + takes, result));
        self.control[control::DISK] = disk::BUSY;
        Ok(true)
    }

    /// Moves one network frame. Returns whether that was possible.
    fn network_transfer(
        &mut self,
        [device, at, len]: [u64; 3],
        devices: &mut impl Devices,
    ) -> Result<bool, Trap> {
        let mut frame = [0; FRAME_SIZE];
        match device {
            dma::NET_SEND => {
                let Some(frame) = frame.get_mut(..len as usize) else { return Ok(false) };
                self.load_bytes(at, frame)?;
                Ok(devices.send_frame(frame))
            }
            dma::NET_RECEIVE => {
                let Some(received) = devices.receive_frame(&mut frame) else { return Ok(false) };
                self.store_bytes(at, &frame[..received.min(len as usize)])?;
                Ok(true)
            }
            _ => Err(Trap::DeviceFault(device)),
        }
    }

    /// Delivers the lowest pending interrupt that has a handler, if a user program
    /// is running with interrupts enabled.
    #[inline(never)]
    fn interrupt(&mut self, devices: &mut impl Devices) -> Result<bool, Trap> {
        if self.timer.is_some() || self.transfer.is_some() {
            let now = self.clock(devices);
            self.expire(now);
        }
        self.control[control::PENDING] |= devices.interrupts(self.time);
        if self.ring != USER_RING || !self.interrupts_enabled {
            return Ok(false);
        }
        let pending = self.control[control::PENDING];
        let Some(irq) =
            (0..IRQ_COUNT).find(|&n| pending >> n & 1 == 1 && self.irq_handlers[n as usize] != 0)
        else {
            return Ok(false);
        };
        self.enter(cause::INTERRUPT + irq, self.irq_handlers[irq as usize], devices)?;
        Ok(true)
    }

    // ---- Instructions ----

    /// Runs one instruction, or enters the kernel for an interrupt. Returns the
    /// status if it was HALT.
    #[inline(always)]
    pub fn step(&mut self, devices: &mut impl Devices) -> Result<Option<u64>, Trap> {
        self.steps -= 1;
        if self.steps == 0 {
            if self.deterministic {
                self.time += DETERMINISTIC_STEP;
                self.steps = 1;
            } else {
                self.steps = STEPS;
            }
            if self.interrupt(devices)? {
                return Ok(None);
            }
        }
        match self.execute(devices) {
            Err(trap) => self.handle(trap, devices).map(|()| None),
            result => result,
        }
    }

    #[inline(always)]
    fn execute(&mut self, devices: &mut impl Devices) -> Result<Option<u64>, Trap> {
        let slot = self.next_instruction()?;
        let ins = &self.cache.instructions[slot];
        if ins.privileged && self.ring != KERNEL_RING {
            return Err(Trap::Privileged(mnemonic(ins.code)));
        }
        let code = ins.code;
        let mut next = self.pc + ins.len as u64;

        // `a` to `d` are the raw operands. `r!(x)` is the register named by x.
        let [a, b, c, d] = ins.args;
        macro_rules! r {
            ($x:expr) => {
                self.registers[$x as usize & 31]
            };
        }
        let carry = self.flag(CARRY);
        let zero = self.flag(ZERO);
        let less = self.flag(SIGN) != self.flag(OVERFLOW);
        let mut jump_if = |condition: bool, target: u64| {
            if condition {
                next = target;
            }
        };

        match code {
            op::MOV => r!(a) = r!(b),
            op::LIT | op::LEA => r!(a) = b,
            op::LOAD8 => r!(a) = self.load(r!(b).wrapping_add(c), 1)?,
            op::LOAD16 => r!(a) = self.load(r!(b).wrapping_add(c), 2)?,
            op::LOAD32 => r!(a) = self.load(r!(b).wrapping_add(c), 4)?,
            op::LOAD64 => r!(a) = self.load(r!(b).wrapping_add(c), 8)?,
            op::STORE8 => self.store(r!(a).wrapping_add(b), 1, r!(c))?,
            op::STORE16 => self.store(r!(a).wrapping_add(b), 2, r!(c))?,
            op::STORE32 => self.store(r!(a).wrapping_add(b), 4, r!(c))?,
            op::STORE64 => self.store(r!(a).wrapping_add(b), 8, r!(c))?,
            op::PUSH => self.push(r!(a))?,
            op::POP => r!(a) = self.pop()?,
            op::CLEAR => r!(a) = 0,
            op::XCHG => self.registers.swap(a as usize, b as usize),
            op::SEXT8 => r!(a) = r!(b) as i8 as u64,
            op::SEXT16 => r!(a) = r!(b) as i16 as u64,
            op::SEXT32 => r!(a) = r!(b) as i32 as u64,
            op::ZEXT8 => r!(a) = r!(b) as u8 as u64,
            op::ZEXT16 => r!(a) = r!(b) as u16 as u64,
            op::ZEXT32 => r!(a) = r!(b) as u32 as u64,
            op::GETSP => r!(a) = self.sp,
            op::SETSP => self.sp = r!(a),
            op::GETFLAGS => r!(a) = self.flags,
            op::SETFLAGS => self.flags = r!(a) & (ZERO | CARRY | SIGN | OVERFLOW),

            op::ADD => r!(a) = self.add(r!(b), r!(c), false),
            op::ADDI => r!(a) = self.add(r!(b), c, false),
            op::SUB => r!(a) = self.sub(r!(b), r!(c), false),
            op::ADC => r!(a) = self.add(r!(b), r!(c), carry),
            op::SBB => r!(a) = self.sub(r!(b), r!(c), carry),
            op::MUL => r!(a) = r!(b).wrapping_mul(r!(c)),
            op::MULHU => r!(a) = ((r!(b) as u128 * r!(c) as u128) >> 64) as u64,
            op::MULHS => {
                r!(a) = ((r!(b) as i64 as i128 * r!(c) as i64 as i128) >> 64) as u64;
            }
            op::DIVU => r!(a) = r!(b).checked_div(r!(c)).ok_or(Trap::DivideByZero)?,
            op::MODU => r!(a) = r!(b).checked_rem(r!(c)).ok_or(Trap::DivideByZero)?,
            op::DIVS | op::MODS if r!(c) == 0 => return Err(Trap::DivideByZero),
            op::DIVS => r!(a) = (r!(b) as i64).wrapping_div(r!(c) as i64) as u64,
            op::MODS => r!(a) = (r!(b) as i64).wrapping_rem(r!(c) as i64) as u64,
            op::NEG => r!(a) = self.sub(0, r!(b), false),
            op::INC => {
                r!(a) = self.add(r!(a), 1, false);
                self.flags = self.flags & !CARRY | u64::from(carry) * CARRY;
            }
            op::DEC => {
                r!(a) = self.sub(r!(a), 1, false);
                self.flags = self.flags & !CARRY | u64::from(carry) * CARRY;
            }
            op::AND => r!(a) = self.logic(r!(b) & r!(c)),
            op::OR => r!(a) = self.logic(r!(b) | r!(c)),
            op::XOR => r!(a) = self.logic(r!(b) ^ r!(c)),
            op::TEST => _ = self.logic(r!(a) & r!(b)),
            op::NOT => r!(a) = !r!(b),
            op::SHL => r!(a) = r!(b).wrapping_shl(r!(c) as u32),
            op::SHR => r!(a) = r!(b).wrapping_shr(r!(c) as u32),
            op::SAR => r!(a) = (r!(b) as i64).wrapping_shr(r!(c) as u32) as u64,
            op::ROL => r!(a) = r!(b).rotate_left(r!(c) as u32 % 64),
            op::ROR => r!(a) = r!(b).rotate_right(r!(c) as u32 % 64),
            op::CMP => _ = self.sub(r!(a), r!(b), false),
            op::CMPI => _ = self.sub(r!(a), b, false),
            op::POPCNT => r!(a) = r!(b).count_ones().into(),
            op::CLZ => r!(a) = r!(b).leading_zeros().into(),
            op::CTZ => r!(a) = r!(b).trailing_zeros().into(),
            op::BSWAP => r!(a) = r!(b).swap_bytes(),

            op::NOP | op::FENCE | op::FLUSH_TLB | op::FLUSH_TLB_ALL => {}
            op::JMP => jump_if(true, a),
            op::JMPR => jump_if(true, r!(a)),
            op::JZ => jump_if(zero, a),
            op::JNZ => jump_if(!zero, a),
            op::JC => jump_if(carry, a),
            op::JNC => jump_if(!carry, a),
            op::JA => jump_if(!carry && !zero, a),
            op::JBE => jump_if(carry || zero, a),
            op::JL => jump_if(less, a),
            op::JGE => jump_if(!less, a),
            op::JG => jump_if(!less && !zero, a),
            op::JLE => jump_if(less || zero, a),
            op::JO => jump_if(self.flag(OVERFLOW), a),
            op::JNO => jump_if(!self.flag(OVERFLOW), a),
            op::LOOP => {
                r!(a) = r!(a).wrapping_sub(1);
                jump_if(r!(a) != 0, b);
            }
            op::CALL => {
                self.push(next)?;
                next = a;
            }
            op::CALLR => {
                self.push(next)?;
                next = r!(a);
            }
            op::RET => next = self.pop()?,
            op::SYSCALL | op::YIELD => {
                let (cause, handler) = if code == op::SYSCALL {
                    (cause::SYSCALL, self.trap_handlers[cause::SYSCALL as usize])
                } else {
                    (cause::INTERRUPT + TIMER_IRQ, self.irq_handlers[TIMER_IRQ as usize])
                };
                if self.ring == USER_RING && handler != 0 {
                    self.pc = next;
                    self.enter(cause, handler, devices)?;
                    return Ok(None);
                } else if code == op::SYSCALL {
                    return Err(Trap::Syscall);
                }
            }

            op::CMOVZ if zero => r!(a) = r!(b),
            op::CMOVNZ if !zero => r!(a) = r!(b),
            op::CMOVC if carry => r!(a) = r!(b),
            op::CMOVNC if !carry => r!(a) = r!(b),
            op::CMOVL if less => r!(a) = r!(b),
            op::CMOVGE if !less => r!(a) = r!(b),
            op::CMOVZ | op::CMOVNZ | op::CMOVC | op::CMOVNC | op::CMOVL | op::CMOVGE => {}
            code @ (op::ATOMIC_XCHG | op::ATOMIC_ADD | op::ATOMIC_AND | op::ATOMIC_OR) => {
                let (at, value) = (r!(b), r!(c));
                let old = self.load(at, 8)?;
                let new = match code {
                    op::ATOMIC_XCHG => value,
                    op::ATOMIC_ADD => old.wrapping_add(value),
                    op::ATOMIC_AND => old & value,
                    _ => old | value,
                };
                self.store(at, 8, new)?;
                r!(a) = old;
            }
            op::ATOMIC_CAS => {
                let (expected, at, new) = (r!(a), r!(b), r!(c));
                let old = self.load(at, 8)?;
                if old == expected {
                    self.store(at, 8, new)?;
                }
                r!(a) = old;
                self.sub(old, expected, false);
            }

            op::MAP_PAGE => {
                let (va, entry) = (r!(b), r!(c) & page::FRAME | r!(d) & page::PERMISSIONS);
                let slot = if va < KERNEL_BASE { self.leaf_entry(r!(a), va)? } else { None };
                if let Some(at) = slot {
                    self.store_entry(at, entry | page::PRESENT);
                }
                self.succeed(slot.is_some());
            }
            op::UNMAP_PAGE | op::SET_PERMISSIONS => {
                let va = r!(b);
                if let Some(at) = if va < KERNEL_BASE { self.leaf_entry(r!(a), va)? } else { None } {
                    let mut entry = self.physical_u64(at).unwrap();
                    entry = if code == op::UNMAP_PAGE {
                        0
                    } else if entry & page::PRESENT != 0 {
                        entry & !page::PERMISSIONS | r!(c) & page::PERMISSIONS
                    } else {
                        entry
                    };
                    self.store_entry(at, entry);
                }
            }
            op::ALLOC_PHYS => {
                let (bitmap, count) = (r!(b), r!(c));
                let mut found = None;
                for index in 0..count.div_ceil(8) {
                    let byte = self.load(bitmap + index, 1)?;
                    let frame = index * 8 + u64::from((!byte as u8).trailing_zeros());
                    if byte != 0xff && frame < count {
                        self.store(bitmap + index, 1, byte | 1 << (frame % 8))?;
                        found = Some(frame);
                        break;
                    }
                }
                if let Some(frame) = found {
                    r!(a) = frame * PAGE_SIZE;
                }
                self.succeed(found.is_some());
            }
            op::FREE_PHYS => {
                let (frame, bitmap) = (r!(a) / PAGE_SIZE, r!(b));
                let byte = self.load(bitmap + frame / 8, 1)?;
                self.store(bitmap + frame / 8, 1, byte & !(1 << (frame % 8)))?;
            }
            op::COPY_PAGE => self.copy(r!(a), r!(b), PAGE_SIZE)?,
            op::ZERO_PAGE => {
                self.store_bytes(r!(a), &[0; PAGE_SIZE as usize])?;
            }

            op::SPAWN => self.spawn(r!(a), r!(b), r!(c), r!(d))?,
            op::CREATE_THREAD => {
                self.spawn(r!(a), r!(b), r!(c), self.control[control::PAGE_TABLE])?;
            }
            op::EXIT => {
                self.store(r!(a) + context::STATUS, 8, r!(b))?;
                self.store(r!(a) + context::ENDED, 8, 1)?;
            }
            op::WAIT => {
                let ended = self.load(r!(b) + context::ENDED, 8)? != 0;
                if ended {
                    r!(a) = self.load(r!(b) + context::STATUS, 8)?;
                }
                self.succeed(ended);
            }
            op::SIGNAL => {
                let at = r!(a) + context::SIGNALS;
                let signals = self.load(at, 8)?;
                self.store(at, 8, signals | 1 << (r!(b) % 64))?;
            }
            op::SET_PRIORITY => self.store(r!(a) + context::PRIORITY, 8, r!(b))?,
            op::GET_PID => r!(a) = self.load(self.control[control::CONTEXT] + context::ID, 8)?,
            op::CONTEXT_SAVE => {
                let (block, ring) = (r!(a), self.ring);
                self.save_context(block, b, ring)?;
            }
            op::CONTEXT_RESTORE => next = self.restore(r!(a), devices)?,

            op::IN => r!(a) = devices.read(r!(b)).ok_or(Trap::DeviceFault(r!(b)))?,
            op::OUT => devices.write(r!(a), r!(b)).ok_or(Trap::DeviceFault(r!(a)))?,
            code @ (op::READ_BLOCK | op::WRITE_BLOCK) => {
                let place = [r!(a), r!(b), r!(c)];
                let started = self.disk_transfer(code == op::WRITE_BLOCK, place, devices)?;
                self.succeed(started);
            }
            op::DMA_SETUP => {
                let worked = match r!(a) {
                    device @ (dma::DRAW | dma::DRAW_PICTURES) => {
                        self.draw(r!(b), r!(c), device == dma::DRAW, devices)
                    }
                    dma::GUEST => self.guest(r!(b), r!(c), devices),
                    dma::SOUND if r!(c) == SOUND_BLOCK as u64 => {
                        let mut samples = [0; SOUND_BLOCK];
                        self.load_bytes(r!(b), &mut samples)?;
                        devices.play(&samples)
                    }
                    device => self.network_transfer([device, r!(b), r!(c)], devices)?,
                };
                self.succeed(worked);
            }
            op::SET_IRQ_HANDLER => {
                let irq = r!(a);
                *self.irq_handlers.get_mut(irq as usize).ok_or(Trap::IllegalInstruction)? = r!(b);
            }
            op::INTERRUPT_ACK => self.control[control::PENDING] &= !(1 << (r!(a) % 64)),
            op::IRQ_ENABLE => self.interrupts_enabled = true,
            op::IRQ_DISABLE => self.interrupts_enabled = false,
            op::WAIT_IRQ => {
                if self.control[control::PENDING] == 0 {
                    let event = if self.deterministic { devices.next_event() } else { None };
                    let until =
                        [self.timer, self.transfer.map(|t| t.0), event].into_iter().flatten().min();
                    if devices.idle(until) {
                        self.control[control::PENDING] |= devices.interrupts(self.time);
                    } else {
                        let at = until.ok_or(Trap::Deadlock)?;
                        if self.deterministic {
                            self.time = self.time.max(at);
                        }
                        self.expire(at);
                        if event == until {
                            self.control[control::PENDING] |= devices.interrupts(self.time);
                        }
                    }
                }
            }
            op::CLOCK_READ => r!(a) = self.clock(devices),
            op::TIMER_SET => {
                let after = r!(a);
                self.timer = (after != 0).then(|| self.clock(devices).saturating_add(after));
            }

            op::HALT => return Ok(Some(r!(a))),
            op::REBOOT => return Err(Trap::Reboot),
            op::PANIC => return Err(Trap::Panic(r!(a), r!(b))),
            op::LOAD_MODULE => {
                let (to, from, len) = (r!(b), r!(c), r!(d));
                let (mut groups, mut digits, mut value, mut at) = (0, 0, 0, 0);
                while at < len {
                    let mut byte = |i| self.load(from.wrapping_add(at + i), 1);
                    // The three characters are E2 80 8B, E2 80 8C and E2 80 8D in UTF-8.
                    if at + 3 <= len && byte(0)? == 0xe2 && byte(1)? == 0x80 {
                        if let digit @ 0x8b..=0x8d = byte(2)? {
                            value = value * 3 + (digit - 0x8b);
                            digits += 1;
                            if digits == 4 {
                                self.store(to.wrapping_add(groups), 1, value)?;
                                (groups, digits, value) = (groups + 1, 0, 0);
                            }
                            at += 3;
                            continue;
                        }
                    }
                    at += 1;
                }
                r!(a) = groups;
                self.succeed(digits == 0);
            }
            op::SET_PAGE_TABLE => self.set_page_table(r!(a)),
            op::GET_CONTROL => {
                r!(a) = *self.control.get(b as usize).ok_or(Trap::IllegalInstruction)?;
            }
            op::SET_CONTROL => {
                let value = r!(b);
                if a as usize == control::PAGE_TABLE {
                    self.set_page_table(value);
                }
                *self.control.get_mut(a as usize).ok_or(Trap::IllegalInstruction)? = value;
            }
            op::SET_TRAP_HANDLER => {
                let cause = r!(a);
                *self.trap_handlers.get_mut(cause as usize).ok_or(Trap::IllegalInstruction)? =
                    r!(b);
            }
            op::SYSRET => {
                let block = self.control[control::CONTEXT];
                let sp = self.load(block + context::SP, 8)?;
                let pc = self.load(block + context::PC, 8)?;
                let flags = self.load(block + context::FLAGS, 8)?;
                let table = self.load(block + context::PAGE_TABLE, 8)?;
                (self.sp, self.flags, self.ring, next) = (sp, flags, USER_RING, pc);
                self.set_page_table(table);
                devices.event(self.time, Event::Leave { pc, page_table: table });
            }
            op::JMP_RING => {
                let ring = r!(b);
                if ring != KERNEL_RING && ring != USER_RING {
                    return Err(Trap::IllegalInstruction);
                }
                (next, self.ring) = (r!(a), ring);
                if ring == USER_RING {
                    let table = self.control[control::PAGE_TABLE];
                    devices.event(self.time, Event::Leave { pc: next, page_table: table });
                }
            }
            op::CHECK_CAPABILITY => {
                let n = r!(c);
                r!(a) = self.load(r!(b).wrapping_add(n / 8), 1)? >> (n % 8) & 1;
            }
            op::LOG => {
                let (at, len) = (r!(a), r!(b).min(LOG_LIMIT as u64));
                let mut message = [0; LOG_LIMIT];
                self.load_bytes(at, &mut message[..len as usize])?;
                devices.log(&message[..len as usize]);
            }
            op::BREAK => return Err(Trap::Breakpoint),

            op::FADD => r!(a) = float::add(r!(b), r!(c)),
            op::FSUB => r!(a) = float::sub(r!(b), r!(c)),
            op::FMUL => r!(a) = float::mul(r!(b), r!(c)),
            op::FDIV => r!(a) = float::div(r!(b), r!(c)),
            op::FMA => r!(a) = float::fma(r!(b), r!(c), r!(d)),
            op::FSQRT => r!(a) = float::sqrt(r!(b)),
            op::FNEG => r!(a) = float::neg(r!(b)),
            op::FABS => r!(a) = float::abs(r!(b)),
            op::FCMP => {
                let (equal, less, unordered) = float::compare(r!(a), r!(b));
                self.flags = u64::from(equal) * ZERO | u64::from(less) * CARRY | u64::from(unordered) * OVERFLOW;
            }
            op::INT_TO_F => r!(a) = float::from_int(r!(b)),
            op::F_TO_INT => r!(a) = float::to_int(r!(b)),
            op::F32_TO_F => r!(a) = float::from_f32(r!(b)),
            op::F_TO_F32 => r!(a) = float::to_f32(r!(b)),
            _ => return Err(Trap::Unimplemented(mnemonic(code))),
        }
        self.pc = next;
        Ok(None)
    }
}

fn mnemonic(code: u8) -> &'static str {
    opcode(code).map_or("", |op| op.mnemonic)
}

#[cfg(test)]
mod tests;
