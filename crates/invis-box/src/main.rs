//! InvisOS without Linux: the virtual machine's core with drivers for the PC that
//! VirtualBox imitates. The first IDE disk holds this program and the kernel, as
//! scripts/box_disk.py puts them there, and is InvisOS's disk 3; the others are its disks 0, 1 and 2.
//!
//! One thing happens at a time. Interrupts only wake the processor from `cpu::sleep`; the
//! drivers look at their hardware every millisecond, and whenever the machine is idle.
#![no_std]
#![no_main]

mod boot;
mod cpu;
mod disk;
mod guest;
mod keyboard;
mod network;
mod screen;
mod sound;

use core::fmt::Write;
use cpu::Clock;
use disk::{Disk, SECTOR};
use invis_vm::{
    BLOCK_SIZE, CONSOLE_IRQ, Cache, Devices, FRAME_SIZE, MEMORY_SIZE, Module, NETWORK_IRQ,
    POINTER_IRQ, SOUND_BLOCK, SOUND_IRQ, Trap, Vm, device,
    starter::{self, State, job},
};
use guest::Guests;
use invis_vm::guest::{DATA, Fields, field, what};
use keyboard::Keyboard;
use network::Card;
use screen::Screen;
use sound::Sound;

/// The text of kernel.i.
const KERNEL: usize = 0x40_0000;
/// The text of the rescue program, behind the longest kernel.
const RESCUE: usize = KERNEL + starter::PLACE_BLOCKS as usize * BLOCK_SIZE;
const _: () = assert!(RESCUE + starter::RESCUE_BLOCKS as usize * BLOCK_SIZE <= MEMORY);
/// The machine's memory, and behind it the cache of the virtual machine.
const MEMORY: usize = 0x100_0000;
const CACHE: usize = MEMORY + MEMORY_SIZE;

const BLOCK_SECTORS: u64 = (BLOCK_SIZE / SECTOR) as u64;
/// Calls of `interrupts` between two looks at the clock, and nanoseconds between two at the hardware.
const STEPS: u32 = 16;
const POLL: u64 = 1_000_000;
/// Looks at the hardware between two updates of the screen.
const FLUSH: u32 = 16;
/// Lines for a step of the mouse's wheel.
const WHEEL: isize = 3;
/// Nanoseconds to let go of a key before a restart.
const LET_GO: u64 = 300_000_000;
/// Nanoseconds to ask whether the old InvisOS should come back, and to read why a new one failed.
const ASK: u64 = 1_500_000_000;
const READ: u64 = 10_000_000_000;
/// Nanoseconds to wait for a network cable.
const CABLE: u64 = 6_000_000_000;

struct Host {
    clock: Clock,
    screen: Screen,
    keyboard: Keyboard,
    card: Option<Card>,
    sound: Option<Sound>,
    /// The last one is the disk we came from.
    disks: [Option<Disk>; 4],
    starter: State,
    /// Until when a new kernel must have said that it works
    trial: Option<u64>,
    guests: Guests,
    /// The card is on and has room: asking it takes long, so it is asked now and then.
    sound_room: bool,
    steps: u32,
    next_poll: u64,
    polls: u32,
}

impl Host {
    fn disk(&self, disk: u64, block: u64) -> Option<&Disk> {
        let disk = self.disks.get(disk as usize)?.as_ref()?;
        (block < disk.sectors / BLOCK_SECTORS).then_some(disk)
    }

    /// Looks at the keyboard and the mouse.
    fn look(&mut self) {
        if self.trial.is_some_and(|end| self.clock.now() > end) {
            trial_failed(&mut self.screen, &self.clock, format_args!("it took too long"));
        }
        self.look_at_sound();
        let typed = self.keyboard.waiting();
        self.keyboard.poll();
        if self.keyboard.for_guests {
            return;
        }
        if !typed && self.keyboard.waiting() {
            self.screen.look_now();
        }
        let wheel = WHEEL * core::mem::take(&mut self.keyboard.wheel);
        let pages = core::mem::take(&mut self.keyboard.pages);
        if self.screen.drawing {
            let up = pages > 0;
            for _ in 0..pages.unsigned_abs() {
                self.keyboard.pretend(if up { b"\x1b[5;2~" } else { b"\x1b[6;2~" });
            }
        } else if self.screen.editing {
            // The editor scrolls by itself: these are its arrows and Page Up and Down.
            for _ in 0..wheel.unsigned_abs() {
                self.keyboard.pretend(if wheel > 0 { b"\x1b[A" } else { b"\x1b[B" });
            }
            for _ in 0..pages.unsigned_abs() {
                self.keyboard.pretend(if pages > 0 { b"\x1b[5~" } else { b"\x1b[6~" });
            }
        } else if wheel != 0 || pages != 0 {
            self.screen.scroll(wheel + pages * self.screen.page());
            self.screen.flush();
        }
    }

    fn look_at_sound(&mut self) {
        self.sound_room = self.sound.as_ref().is_some_and(|s| s.on && s.room() > 0);
    }

    fn raised(&mut self) -> u64 {
        let frame = self.card.as_mut().is_some_and(|card| card.waiting() > 0);
        let console = !self.keyboard.for_guests;
        u64::from(console && self.keyboard.waiting()) << CONSOLE_IRQ
            | u64::from(frame) << NETWORK_IRQ
            | u64::from(console && self.keyboard.has_moved()) << POINTER_IRQ
            | u64::from(self.sound_room) << SOUND_IRQ
    }

    /// The keys that were typed for guests, and what the mouse did.
    fn keys(&mut self, fields: &mut Fields, data: &mut [u8; DATA]) {
        self.keyboard.poll();
        let mut count = 0;
        while let Some(code) = self.keyboard.take() {
            data[count] = code;
            count += 1;
        }
        fields[field::COUNT] = count as u64;
        fields[field::VALUE] = self.keyboard.take_move();
    }
}

impl Devices for Host {
    fn read(&mut self, register: u64) -> Option<u64> {
        match register {
            device::CONSOLE => {
                self.screen.flush();
                loop {
                    self.look();
                    if !self.keyboard.for_guests && let Some(byte) = self.keyboard.take() {
                        return Some(byte.into());
                    }
                    cpu::sleep();
                }
            }
            device::CONSOLE_STATUS => {
                Some(if !self.keyboard.for_guests && self.keyboard.waiting() { device::BYTE } else { device::NOTHING })
            }
            device::REAL_TIME => Some(cpu::real_time()),
            device::RANDOM => cpu::random(),
            device::CONSOLE_SIZE => Some(self.screen.size()),
            device::SCREEN => {
                let size = self.screen.picture().map(|(_, width, height)| height << 16 | width);
                Some(size.unwrap_or(0) as u64)
            }
            device::POINTER if self.keyboard.for_guests => Some(0),
            device::POINTER => Some(self.keyboard.take_move()),
            device::SOUND => Some(self.sound.as_ref().map_or(0, |s| 1 + s.room() as u64)),
            device::GUESTS => Some(self.guests.most()),
            device::NET_ADDRESS => Some(self.card.as_ref().map_or(0, |card| card.address)),
            device::NET_LENGTH => Some(self.card.as_mut().map_or(0, |card| card.waiting() as u64)),
            _ => {
                let disk = register.checked_sub(device::DISK_SIZE).filter(|&n| n < device::DISKS)?;
                let disk = self.disks.get(disk as usize).copied().flatten();
                Some(disk.map_or(0, |disk| disk.sectors / BLOCK_SECTORS))
            }
        }
    }

    fn write(&mut self, register: u64, value: u64) -> Option<()> {
        match register {
            device::CONSOLE => self.screen.put(value as u8),
            device::NET_ADDRESS => {
                let card = self.card.as_mut()?;
                if value > 1 {
                    card.also(value);
                    return Some(());
                }
                // What is sent before the cable is in gets lost, and with it the first questions.
                let patience = self.clock.now() + CABLE;
                while value != 0 && !card.linked() && self.clock.now() < patience {
                    cpu::sleep();
                }
                card.turn(value != 0);
            }
            device::SCREEN => {
                self.screen.picture()?;
                self.screen.draw(value != 0);
                self.keyboard.point(value != 0);
            }
            device::SOUND => {
                self.sound.as_mut()?.turn(value != 0);
                self.look_at_sound();
            }
            device::POINTER => {
                self.screen.picture()?;
                self.keyboard.tell_keys(value != 0);
            }
            device::GUESTS if value == 0 => {
                self.guests.end_all();
                self.keyboard.give_to_guests(false);
            }
            _ => return None,
        }
        Some(())
    }

    fn now(&mut self) -> u64 {
        self.clock.now()
    }

    fn interrupts(&mut self, _time: u64) -> u64 {
        self.steps += 1;
        if self.steps >= STEPS {
            self.steps = 0;
            let now = self.clock.now();
            if now >= self.next_poll {
                self.next_poll = now + POLL;
                self.look();
                self.polls += 1;
                if self.polls % FLUSH == 0 {
                    self.screen.flush();
                }
            }
        }
        self.raised()
    }

    fn idle(&mut self, until: Option<u64>) -> bool {
        self.screen.flush();
        loop {
            self.look();
            if self.raised() != 0 {
                return true;
            }
            if until.is_some_and(|until| self.clock.now() >= until) {
                return false;
            }
            cpu::sleep();
        }
    }

    fn read_block(&mut self, disk: u64, block: u64, data: &mut [u8; BLOCK_SIZE]) -> Option<bool> {
        Some(self.disk(disk, block)?.read(block * BLOCK_SECTORS, data))
    }

    fn write_block(&mut self, disk: u64, block: u64, data: &[u8; BLOCK_SIZE]) -> Option<bool> {
        let to = *self.disk(disk, block)?;
        if disk == starter::DISK && !self.starter.may_write(block) {
            return Some(false);
        }
        let written = to.write(block * BLOCK_SECTORS, data);
        if written && disk == starter::DISK && starter::ends_trial(block, data) {
            self.trial = None;
        }
        Some(written)
    }

    fn play(&mut self, samples: &[u8; SOUND_BLOCK]) -> bool {
        let done = self.sound.as_mut().is_some_and(|sound| sound.play(samples));
        self.look_at_sound();
        done
    }

    fn send_frame(&mut self, frame: &[u8]) -> bool {
        self.card.as_mut().map(|card| card.send(frame)).is_some()
    }

    fn receive_frame(&mut self, frame: &mut [u8; FRAME_SIZE]) -> Option<usize> {
        self.card.as_mut()?.receive(frame)
    }

    fn screen(&mut self) -> Option<invis_vm::Screen<'_>> {
        let (pixels, width, height) = self.screen.picture()?;
        Some(invis_vm::Screen { pixels, width, height })
    }

    fn guest(&mut self, fields: &mut Fields, data: &mut [u8; DATA]) -> bool {
        let (number, count, place) =
            (fields[field::GUEST], fields[field::COUNT] as usize, fields[field::PLACE]);
        match fields[field::WHAT] {
            what::MAKE => self.guests.make(number, place, fields),
            what::RUN => {
                let worked = self.guests.run(number, fields, data);
                fields[field::NOW] = self.clock.now();
                self.steps = STEPS; // look at the hardware soon
                worked
            }
            what::READ => self.guests.copy(number, place, &mut data[..count], false),
            what::WRITE => {
                fields[field::COUNT] = 0;
                self.guests.copy(number, place, &mut data[..count], true)
            }
            what::END => self.guests.end(number),
            what::SHOW => self.guests.picture(number, fields).is_some_and(|(at, width, height, row)| {
                // SAFETY: it lies in the guest's memory, and the guest isn't running.
                unsafe { self.screen.show(at as *const u8, width, height, row) }
            }),
            what::KEYS => {
                match fields[field::VALUE] {
                    guests @ (0 | 1) => self.keyboard.give_to_guests(guests == 1),
                    2 if self.keyboard.for_guests => self.keys(fields, data),
                    _ => return false,
                }
                true
            }
            what::SAY => {
                data[..count].iter().for_each(|&byte| self.screen.send(byte));
                fields[field::COUNT] = 0;
                true
            }
            what::LETTERS => {
                *data = self.screen.letters();
                fields[field::COUNT] = DATA as u64;
                true
            }
            _ => false,
        }
    }

    fn log(&mut self, message: &[u8]) {
        let _ = self.screen.write_str("invis-box: log: ");
        message.iter().for_each(|byte| self.screen.put(*byte));
        self.screen.put(b'\n');
    }
}

/// Says why the machine stops, and leaves it on the screen.
fn give_up(screen: &mut Screen, why: core::fmt::Arguments) -> ! {
    if screen.drawing {
        screen.draw(false);
    }
    let _ = writeln!(screen, "\ninvis-box: {why}");
    screen.flush();
    cpu::stop()
}

/// Reads a file of `len` bytes from the disk we came from to `address`.
fn load(disk: &Disk, block: u64, len: usize, address: usize) -> Result<&'static [u8], &'static str> {
    // SAFETY: the two places that this is called with have room for the longest that a state can have.
    let room = unsafe { core::slice::from_raw_parts_mut(address as *mut u8, len.next_multiple_of(SECTOR)) };
    for (i, part) in room.chunks_mut(BLOCK_SIZE).enumerate() {
        if !disk.read((block + i as u64) * BLOCK_SECTORS, part) {
            return Err("the kernel can't be read from the disk");
        }
    }
    Ok(&room[..len])
}

/// Decides which kernel to start, and writes that down.
fn choose(disk: &Disk, clock: &Clock, keyboard: &mut Keyboard, screen: &mut Screen) -> Result<State, &'static str> {
    let mut block = [0; BLOCK_SIZE];
    if !disk.read(starter::STATE * BLOCK_SECTORS, &mut block) {
        return Err("the disk can't be read");
    }
    let found = State::read(&block).ok_or("the disk doesn't say which kernel to start")?;
    let mut state = found;
    state.begin();
    if state.undo == 1 && state.job == job::NONE {
        let _ = writeln!(screen, "Press u now to go back to the InvisOS before the last update.");
        screen.flush();
        let end = clock.now() + ASK;
        while clock.now() < end {
            keyboard.poll();
            while let Some(byte) = keyboard.take() {
                if byte == b'u' && state.job == job::NONE {
                    state.go_back();
                }
            }
            cpu::sleep();
        }
    }
    if state.on_trial() {
        let _ = writeln!(screen, "Trying the new InvisOS. If it doesn't work, the old one comes back.");
    }
    state.write(&mut block);
    if state != found && !disk.write(starter::STATE * BLOCK_SECTORS, &block) {
        return Err("the disk can't be written");
    }
    Ok(state)
}

/// The new InvisOS failed its trial: the next start takes the old one.
fn trial_failed(screen: &mut Screen, clock: &Clock, why: core::fmt::Arguments) -> ! {
    if screen.drawing {
        screen.draw(false);
    }
    let _ = writeln!(screen, "\ninvis-box: {why}\ninvis-box: the new InvisOS doesn't work, so the old one comes back.");
    screen.flush();
    let end = clock.now() + READ;
    while clock.now() < end {
        cpu::sleep();
    }
    cpu::reset()
}

#[unsafe(no_mangle)]
extern "C" fn box_main() -> ! {
    let mut screen = Screen::new();
    cpu::interrupts_init();
    let memory = CACHE + size_of::<Cache>();
    if cpu::memory_size() < memory as u64 {
        give_up(&mut screen, format_args!("this needs {} MiB of memory", memory.div_ceil(1 << 20)));
    }
    let Some(first) = Disk::find(0) else {
        give_up(&mut screen, format_args!("there is no first IDE disk"));
    };
    let (clock, mut keyboard) = (Clock::new(), Keyboard::new());
    let starter = match choose(&first, &clock, &mut keyboard, &mut screen) {
        Ok(state) => state,
        Err(why) => give_up(&mut screen, format_args!("{why}")),
    };
    let trial = starter.on_trial().then(|| clock.now() + starter::PATIENCE);
    let (place, len) = starter.kernel();
    let text = load(&first, place, len, KERNEL);
    let rescue = starter.rescue().map_or(Ok(&[][..]), |len| load(&first, starter::RESCUE, len, RESCUE));
    let memory = unsafe { core::slice::from_raw_parts_mut(MEMORY as *mut u8, MEMORY_SIZE) };
    // SAFETY: all zero bytes is a valid cache, and nothing else is there.
    let cache = unsafe {
        core::ptr::write_bytes(CACHE as *mut Cache, 0, 1);
        &mut *(CACHE as *mut Cache)
    };
    let mut vm = Vm::new(memory, cache);
    let started = text.and_then(|text| {
        let module = [Module { name: starter::RESCUE_NAME, text: rescue? }];
        let modules = if starter.rescue().is_some() { &module[..] } else { &[] };
        let text = core::str::from_utf8(text).map_err(|_| "the kernel is damaged")?;
        vm.boot(text, modules).map_err(|_| "the kernel isn't a program")
    });
    if let Err(why) = started {
        if trial.is_some() {
            trial_failed(&mut screen, &clock, format_args!("{why}"));
        }
        give_up(&mut screen, format_args!("{why}"));
    }
    vm.deterministic = false; // real time, not a count of instructions
    let mut host = Host {
        clock,
        screen,
        keyboard,
        card: Card::find(),
        sound: Sound::find(),
        disks: [1, 2, 3, 0].map(Disk::find),
        starter,
        trial,
        guests: Guests::new((CACHE + size_of::<Cache>()) as u64, cpu::memory_size()),
        sound_room: false,
        steps: 0,
        next_poll: 0,
        polls: 0,
    };
    let result = vm.run(&mut host);
    host.screen.flush();
    if host.trial.is_some() && !matches!(result, Err(Trap::Reboot)) {
        trial_failed(&mut host.screen, &host.clock, format_args!("it stopped: {result:?}"));
    }
    match result {
        Ok(0) => cpu::power_off(),
        Ok(status) => give_up(&mut host.screen, format_args!("stopped with status {status}")),
        Err(Trap::Reboot) => {
            // Enter is still being let go. If half of that code were left in the keyboard's
            // controller, the first key after the restart would be lost.
            let end = host.clock.now() + LET_GO;
            while host.clock.now() < end {
                host.keyboard.poll();
                while host.keyboard.take().is_some() {}
                cpu::sleep();
            }
            cpu::reset()
        }
        Err(Trap::Panic(at, len)) => {
            let _ = write!(host.screen, "\npanic: ");
            for byte in (0..len.min(1024)).map_while(|i| vm.peek(at.wrapping_add(i))) {
                host.screen.put(byte);
            }
            give_up(&mut host.screen, format_args!("panic at pc {}", vm.pc))
        }
        Err(trap) => give_up(&mut host.screen, format_args!("trap at pc {}: {trap}", vm.pc)),
    }
}

/// A trap of the processor: a bug in this program. `stack` has the vector, perhaps an
/// error code, and then the address it happened at.
#[unsafe(no_mangle)]
extern "C" fn box_fault(vector: u64, stack: *const [u64; 3]) -> ! {
    let mut screen = Screen::new();
    let [_, a, b] = unsafe { *stack };
    give_up(&mut screen, format_args!("processor trap {vector} ({a:#x} {b:#x})"))
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let mut screen = Screen::new();
    give_up(&mut screen, format_args!("{info}"))
}

// Named by the ready-made parts of Rust's library, but never called.
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}
#[unsafe(no_mangle)]
extern "C" fn _Unwind_Resume() -> ! {
    cpu::stop()
}
