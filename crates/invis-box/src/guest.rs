//! Guests: other operating systems, each on a virtual PC of its own, with AMD's virtual machines
//! (SVM) and nested page tables. docs/ISA.md describes the blocks that a program in InvisOS sends.
//!
//! Only what needs the PC's own processor is here: entering a guest, its memory, and what belongs
//! to a processor, such as cpuid. Everything else that a guest wants from outside goes to the program.
//! What the program says about a guest is never trusted with more than that guest: it sets
//! registers, and the rest of the VMCB is only written here.

use core::arch::x86_64::{__cpuid, __cpuid_count, _rdtsc};
use core::arch::{asm, global_asm};
use core::ptr::{copy_nonoverlapping, write_bytes};
use invis_vm::guest::{DATA, Fields, field, why};

/// Guests at the same time.
pub const GUESTS: usize = 2;

const PAGE: u64 = 4096;
/// Memory for guests is given out in pages of this size.
const BIG: u64 = 2 << 20;
const BIG_PAGES: usize = 2048;
const LEAST: u64 = 32 << 20;
const MOST: u64 = 3 << 30;
/// Where a guest finds the pixels of its graphics card, and how many bytes they have.
const PIXELS: u64 = 0xe000_0000;
const PIXELS_SIZE: u64 = 16 << 20;
/// And where memory for the registers of another device is, one big page.
const REGISTERS: u64 = 0xf000_0000;

/// Places in the big page that a guest needs for itself.
const NESTED: u64 = PAGE; // six tables
const VECTORS: u64 = 7 * PAGE;
const PORT_MAP: u64 = 8 * PAGE; // three pages
const MSR_MAP: u64 = 11 * PAGE; // two pages

/// Places in a VMCB.
mod vmcb {
    pub const STOPS: u64 = 0x00c;
    pub const STOPS_AMD: u64 = 0x010;
    pub const PORT_MAP: u64 = 0x040;
    pub const MSR_MAP: u64 = 0x048;
    pub const NUMBER: u64 = 0x058;
    pub const FORGET: u64 = 0x05c;
    pub const INTERRUPTS: u64 = 0x060;
    pub const SHADOW: u64 = 0x068;
    pub const REASON: u64 = 0x070;
    pub const INFO: u64 = 0x078;
    pub const INFO_2: u64 = 0x080;
    pub const CUT_OFF: u64 = 0x088;
    pub const NESTING: u64 = 0x090;
    pub const EVENT: u64 = 0x0a8;
    pub const NESTED: u64 = 0x0b0;
    pub const ES: u64 = 0x400;
    pub const CS: u64 = 0x410;
    pub const SS: u64 = 0x420;
    pub const DS: u64 = 0x430;
    pub const GDTR: u64 = 0x460;
    pub const LDTR: u64 = 0x470;
    pub const IDTR: u64 = 0x480;
    pub const TR: u64 = 0x490;
    pub const EFER: u64 = 0x4d0;
    pub const CR3: u64 = 0x550;
    pub const CR0: u64 = 0x558;
    pub const DR7: u64 = 0x560;
    pub const DR6: u64 = 0x568;
    pub const RFLAGS: u64 = 0x570;
    pub const RIP: u64 = 0x578;
    pub const RSP: u64 = 0x5d8;
    pub const RAX: u64 = 0x5f8;
    pub const PAT: u64 = 0x668;
}

const EFER: u32 = 0xc000_0080;
const VM_CR: u32 = 0xc001_0114;
const HOST_SAVE: u32 = 0xc001_0117;
const SVME: u64 = 1 << 12;
/// Special registers that belong to the guest alone, so they don't stop it: those of sysenter
/// and syscall, and where fs and gs start.
const FREE_MSRS: [u64; 10] =
    [0x174, 0x175, 0x176, 0x2081, 0x2082, 0x2083, 0x2084, 0x2100, 0x2101, 0x2102];

const RAX: usize = 0;
const RCX: usize = 1;
const RDX: usize = 2;
const RBX: usize = 3;
const RSP: usize = 4;
const RSI: usize = 6;
const RDI: usize = 7;

const UNKNOWN_INSTRUCTION: u64 = 6;
const NOT_ALLOWED: u64 = 13;

/// The interrupt is for the guest: a flag for all numbers up to 255.
const GIVEN: u64 = 256;
const VALID: u64 = 1 << 31;

unsafe extern "C" {
    /// Runs a guest until something stops it. `vectors` has its vector registers.
    fn guest_enter(registers: *mut u64, vmcb: u64, vectors: u64);
}

global_asm!(
    r#"
    .text
    .balign 16
    .global guest_enter
guest_enter:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    sub rsp, 520                # a multiple of 16 again, for the vector registers of the host
    fxsave64 [rsp]
    fxrstor64 [rdx]
    push rdx
    push rdi
    mov rax, rsi
    clgi                        # nothing interrupts the switch, but the guest can be
    sti
    vmload rax
    mov rcx, [rdi + 8]
    mov rdx, [rdi + 16]
    mov rbx, [rdi + 24]
    mov rbp, [rdi + 40]
    mov rsi, [rdi + 48]
    mov r8, [rdi + 64]
    mov r9, [rdi + 72]
    mov r10, [rdi + 80]
    mov r11, [rdi + 88]
    mov r12, [rdi + 96]
    mov r13, [rdi + 104]
    mov r14, [rdi + 112]
    mov r15, [rdi + 120]
    mov rdi, [rdi + 56]
    vmrun rax
    vmsave rax
    cli
    xchg rdi, [rsp]
    mov [rdi + 8], rcx
    mov [rdi + 16], rdx
    mov [rdi + 24], rbx
    mov [rdi + 40], rbp
    mov [rdi + 48], rsi
    mov [rdi + 64], r8
    mov [rdi + 72], r9
    mov [rdi + 80], r10
    mov [rdi + 88], r11
    mov [rdi + 96], r12
    mov [rdi + 104], r13
    mov [rdi + 112], r14
    mov [rdi + 120], r15
    pop qword ptr [rdi + 56]
    pop rdx
    fxsave64 [rdx]
    fxrstor64 [rsp]
    cld
    stgi
    sti                         # the timer or the keyboard may be waiting
    nop
    cli
    add rsp, 520
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
"#
);

fn read_msr(number: u32) -> u64 {
    let (low, high): (u32, u32);
    unsafe { asm!("rdmsr", in("ecx") number, out("eax") low, out("edx") high, options(nostack)) };
    u64::from(high) << 32 | u64::from(low)
}

fn write_msr(number: u32, value: u64) {
    unsafe {
        asm!("wrmsr", in("ecx") number, in("eax") value as u32, in("edx") (value >> 32) as u32,
            options(nostack));
    }
}

/// Physical memory, which lies at its own address.
fn get(address: u64) -> u64 {
    unsafe { (address as *const u64).read_volatile() }
}
fn set(address: u64, value: u64) {
    unsafe { (address as *mut u64).write_volatile(value) }
}
fn get32(address: u64) -> u32 {
    unsafe { (address as *const u32).read_volatile() }
}
fn set32(address: u64, value: u32) {
    unsafe { (address as *mut u32).write_volatile(value) }
}

/// What the guest waits for: a value from a port.
#[derive(Clone, Copy)]
enum Asked {
    Nothing,
    One { size: u64, next: u64 },
    Row(Row),
}

/// `ins` or `outs`: how many bytes go to which address, and the registers afterwards.
#[derive(Clone, Copy)]
struct Row {
    address: u64,
    bytes: u64,
    pointer: usize,
    pointer_after: u64,
    count_after: u64,
    next: u64,
}

struct Guest {
    /// The big page for itself, which begins with the VMCB; then its memory, its pixels and the registers.
    own: u64,
    memory: u64,
    size: u64,
    pixels: u64,
    registers: u64,
    /// An interrupt or error that has to come before anything else.
    event: u64,
    asked: Asked,
    stops: u64,
}

pub struct Guests {
    /// Memory for guests, from `first` on, and which big pages are in use.
    first: u64,
    pages: usize,
    used: [bool; BIG_PAGES],
    guests: [Option<Guest>; GUESTS],
    ready: bool,
}

impl Guests {
    /// Turns virtual machines on, if this processor has them. Memory from `free` to `end` is theirs.
    pub fn new(free: u64, end: u64) -> Self {
        let first = free.next_multiple_of(BIG);
        let pages = (end.saturating_sub(first) / BIG).min(BIG_PAGES as u64) as usize;
        let mut guests =
            Guests { first, pages, used: [false; BIG_PAGES], guests: [const { None }; GUESTS], ready: false };
        let known = __cpuid(0x8000_0000).eax >= 0x8000_000a
            && __cpuid(0x8000_0001).ecx & 4 != 0
            && __cpuid(0x8000_000a).edx & 1 != 0;
        if !known || read_msr(VM_CR) & 0x10 != 0 {
            return guests; // no SVM or no nested paging, or the BIOS has turned it off
        }
        let Some(page) = guests.take(1) else { return guests };
        write_msr(EFER, read_msr(EFER) | SVME);
        write_msr(HOST_SAVE, page);
        guests.ready = true;
        guests
    }

    pub fn most(&self) -> u64 {
        if self.ready { GUESTS as u64 } else { 0 }
    }

    /// Big pages in a row, all zero.
    fn take(&mut self, count: u64) -> Option<u64> {
        let count = count as usize;
        let start = (0..(self.pages + 1).saturating_sub(count))
            .find(|&start| !self.used[start..start + count].contains(&true))?;
        self.used[start..start + count].fill(true);
        let address = self.first + start as u64 * BIG;
        unsafe { write_bytes(address as *mut u8, 0, count * BIG as usize) };
        Some(address)
    }

    fn give_back(&mut self, address: u64, bytes: u64) {
        let start = ((address - self.first) / BIG) as usize;
        self.used[start..start + (bytes / BIG) as usize].fill(false);
    }

    pub fn end(&mut self, number: u64) -> bool {
        let Some(guest) = self.guests.get_mut(number as usize).and_then(Option::take) else { return false };
        self.give_back(guest.own, BIG);
        self.give_back(guest.memory, guest.size);
        self.give_back(guest.pixels, PIXELS_SIZE);
        self.give_back(guest.registers, BIG);
        true
    }

    pub fn end_all(&mut self) {
        (0..GUESTS as u64).for_each(|number| {
            self.end(number);
        });
    }

    pub fn make(&mut self, number: u64, size: u64, fields: &mut Fields) -> bool {
        if !self.ready || number >= GUESTS as u64 {
            return false;
        }
        if self.guests[number as usize].is_none() {
            if !(LEAST..=MOST).contains(&size) || size % BIG != 0 {
                return false;
            }
            let sizes = [BIG, size, PIXELS_SIZE, BIG];
            let parts = sizes.map(|bytes| self.take(bytes / BIG));
            let [Some(own), Some(memory), Some(pixels), Some(registers)] = parts else {
                for (part, bytes) in parts.into_iter().zip(sizes) {
                    part.inspect(|&address| self.give_back(address, bytes));
                }
                return false;
            };
            let guest = Guest { own, memory, size, pixels, registers, event: 0, asked: Asked::Nothing, stops: 0 };
            guest.map();
            self.guests[number as usize] = Some(guest);
        }
        let Some(guest) = &mut self.guests[number as usize] else { return false };
        guest.reset(number + 1, fields);
        true
    }

    fn guest(&mut self, number: u64) -> Option<&mut Guest> {
        self.guests.get_mut(number as usize)?.as_mut()
    }

    /// Copies between a guest's memory and `data`.
    pub fn copy(&mut self, number: u64, place: u64, data: &mut [u8], write: bool) -> bool {
        let Some(at) = self.guest(number).and_then(|guest| guest.part(place, data.len() as u64)) else {
            return false;
        };
        unsafe {
            if write {
                copy_nonoverlapping(data.as_ptr(), at as *mut u8, data.len());
            } else {
                copy_nonoverlapping(at as *const u8, data.as_mut_ptr(), data.len());
            }
        }
        true
    }

    /// A picture in a guest's memory: `height` rows of `width` pixels, `row` bytes apart.
    pub fn picture(&mut self, number: u64, fields: &Fields) -> Option<(u64, usize, usize, usize)> {
        let [width, height, row] = [field::WIDTH, field::HEIGHT, field::ROW].map(|n| fields[n]);
        if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) || !(4 * width..=1 << 16).contains(&row) {
            return None;
        }
        let at = self.guest(number)?.part(fields[field::PLACE], row * (height - 1) + 4 * width)?;
        Some((at, width as usize, height as usize, row as usize))
    }

    /// Runs a guest until it wants something, or a millisecond is over.
    pub fn run(&mut self, number: u64, fields: &mut Fields, data: &mut [u8; DATA]) -> bool {
        let Some(guest) = self.guest(number) else { return false };
        guest.run(fields, data);
        true
    }
}

impl Guest {
    fn get(&self, place: u64) -> u64 {
        get(self.own + place)
    }
    fn set(&self, place: u64, value: u64) {
        set(self.own + place, value);
    }
    fn get32(&self, place: u64) -> u32 {
        get32(self.own + place)
    }
    fn set32(&self, place: u64, value: u32) {
        set32(self.own + place, value);
    }

    /// Where `len` bytes of the guest's memory really are, if it has them: they may lie in its
    /// memory, among its pixels or among the registers.
    fn part(&self, place: u64, len: u64) -> Option<u64> {
        let inside = |start: u64, size: u64, real: u64| {
            let from = place.checked_sub(start)?;
            (from <= size && len <= size - from).then_some(real + from)
        };
        self.parts().into_iter().find_map(|(start, size, real)| inside(start, size, real))
    }

    /// All that the guest can reach: from where, how much, and where it really is.
    fn parts(&self) -> [(u64, u64, u64); 3] {
        [(0, self.size, self.memory), (PIXELS, PIXELS_SIZE, self.pixels), (REGISTERS, BIG, self.registers)]
    }

    /// The nested page tables: 4 GiB, in pages of 2 MiB.
    fn map(&self) {
        let table = |n: u64| self.own + NESTED + n * PAGE;
        set(table(0), table(1) | 7);
        (0..4).for_each(|n| set(table(1) + 8 * n, table(2 + n) | 7));
        for (start, size, real) in self.parts() {
            for page in 0..size / BIG {
                set(table(2) + 8 * (start / BIG + page), real + page * BIG | 0x87);
            }
        }
    }

    fn segment(&self, place: u64, kind: u64, limit: u64) {
        self.set(place, kind << 16 | limit << 32);
        self.set(place + 8, 0);
    }

    /// A processor as a BIOS leaves it when it starts the system on the first disk.
    fn reset(&mut self, number: u64, fields: &mut Fields) {
        unsafe {
            write_bytes(self.own as *mut u8, 0, PAGE as usize);
            write_bytes((self.own + VECTORS) as *mut u8, 0, PAGE as usize);
            write_bytes((self.own + PORT_MAP) as *mut u8, 0xff, 5 * PAGE as usize);
            for place in FREE_MSRS {
                let bits = (self.own + MSR_MAP + place / 4) as *mut u8;
                *bits &= !(3 << (place % 4 * 2));
            }
        }
        // What stops the guest: interrupts for us, cpuid, invd, hlt, invlpga, ports, special
        // registers and a crash; then all of SVM, monitor, mwait and xsetbv.
        self.set32(vmcb::STOPS, 1 | 1 << 18 | 1 << 22 | 1 << 24 | 1 << 26 | 1 << 27 | 1 << 28 | 1 << 31);
        self.set32(vmcb::STOPS_AMD, 0x7f | 15 << 10);
        self.set(vmcb::PORT_MAP, self.own + PORT_MAP);
        self.set(vmcb::MSR_MAP, self.own + MSR_MAP);
        self.set32(vmcb::NUMBER, number as u32);
        self.set32(vmcb::FORGET, 1);
        self.set(vmcb::NESTING, 1);
        self.set(vmcb::NESTED, self.own + NESTED);
        for place in (vmcb::ES..=0x450).step_by(16) {
            self.segment(place, 0x93, 0xffff);
        }
        self.segment(vmcb::CS, 0x9b, 0xffff);
        self.segment(vmcb::GDTR, 0, 0xffff);
        self.segment(vmcb::LDTR, 0x82, 0xffff);
        self.segment(vmcb::IDTR, 0, 0x3ff);
        self.segment(vmcb::TR, 0x8b, 0xffff);
        self.set(vmcb::EFER, SVME);
        self.set(vmcb::CR0, 0x10);
        self.set(vmcb::DR7, 0x400);
        self.set(vmcb::DR6, 0xffff_0ff0);
        self.set(vmcb::PAT, 0x0007_0406_0007_0406);
        // Vector registers as after power-on
        set(self.own + VECTORS, 0x37f);
        set(self.own + VECTORS + 24, 0x1f80);
        (self.event, self.asked) = (0, Asked::Nothing);
        fields[field::REGISTERS..field::REGISTERS + 16].fill(0);
        fields[field::REGISTERS + RSP] = 0x7000;
        fields[field::REGISTERS + RDX] = 0x80;
        fields[field::RIP] = 0x7c00;
        fields[field::RFLAGS] = 0x202;
        self.tell(fields);
    }

    /// Puts into the block what isn't among the registers.
    fn tell(&self, fields: &mut Fields) {
        for (n, segment) in [vmcb::ES, vmcb::CS, vmcb::SS, vmcb::DS].into_iter().enumerate() {
            fields[field::SEGMENTS + n] = self.get(segment + 8);
        }
        fields[field::CR0] = self.get(vmcb::CR0);
        fields[field::STOPS] = self.stops;
        fields[field::OPEN] = self.open(fields).into();
    }

    /// Can the guest take an interrupt now?
    fn open(&self, fields: &Fields) -> bool {
        self.event == 0 && fields[field::RFLAGS] & 0x200 != 0 && self.get(vmcb::SHADOW) & 1 == 0
    }

    /// Where a guest's address really is, through its own page tables if it has turned them on.
    fn find(&self, address: u64) -> Option<u64> {
        let mut at = address;
        if self.get(vmcb::CR0) >> 31 & 1 != 0 {
            if self.get(vmcb::EFER) & 0x400 == 0 {
                return None; // only the tables of 64-bit mode are known here
            }
            let mut table = self.get(vmcb::CR3) & 0x000f_ffff_ffff_f000;
            let mut shift = 39;
            loop {
                let entry = get(self.part(table + (address >> shift & 511) * 8, 8)?);
                if entry & 1 == 0 {
                    return None;
                }
                table = entry & 0x000f_ffff_ffff_f000;
                if shift == 12 || shift < 39 && entry & 0x80 != 0 {
                    let inside = (1 << shift) - 1;
                    at = table & !inside | address & inside;
                    break;
                }
                shift -= 9;
            }
        }
        self.part(at, 1)
    }

    /// Copies between `data` and an address of the guest, a page at a time. Err has the address
    /// that isn't there.
    fn move_row(&self, address: u64, data: &mut [u8], to_guest: bool) -> Result<(), u64> {
        let mut done = 0;
        while done < data.len() {
            let from = address.wrapping_add(done as u64);
            let count = (data.len() - done).min((PAGE - from % PAGE) as usize);
            let at = self.find(from).ok_or(from)?;
            let data = &mut data[done..done + count];
            unsafe {
                if to_guest {
                    copy_nonoverlapping(data.as_ptr(), at as *mut u8, count);
                } else {
                    copy_nonoverlapping(at as *const u8, data.as_mut_ptr(), count);
                }
            }
            done += count;
        }
        Ok(())
    }

    /// The guest's next step is an error, as if its processor had refused the instruction.
    fn refuse(&mut self, error: u64) {
        self.event = error | 3 << 8 | VALID;
        if error == NOT_ALLOWED && self.get(vmcb::CR0) & 1 != 0 {
            self.event |= 1 << 11;
        }
    }

    fn run(&mut self, fields: &mut Fields, data: &mut [u8; DATA]) {
        fields[field::WHY] = 0;
        if let Err(place) = self.answer(fields, data) {
            (fields[field::WHY], fields[field::PLACE]) = (why::MEMORY, place);
        }
        fields[field::COUNT] = 0;
        fields[field::TIMES] = 0;
        // One interrupt, if the guest can take it.
        let interrupt = core::mem::take(&mut fields[field::INTERRUPT]);
        if interrupt & GIVEN != 0 && self.open(fields) {
            self.event = interrupt & 255 | VALID;
        }
        while fields[field::WHY] == 0 {
            let stops = self.get32(vmcb::STOPS);
            if fields[field::WANTED] == 1 {
                // An interrupt that never comes, only to stop when it could.
                self.set32(vmcb::INTERRUPTS, 1 << 24 | 1 << 20 | 15 << 16 | 1 << 8);
                self.set32(vmcb::STOPS, stops | 1 << 4);
            } else {
                self.set32(vmcb::INTERRUPTS, 1 << 24); // only its own interrupts are its business
                self.set32(vmcb::STOPS, stops & !(1 << 4));
            }
            let event = core::mem::take(&mut self.event);
            self.set(vmcb::EVENT, event);
            self.set(vmcb::RAX, fields[field::REGISTERS + RAX]);
            self.set(vmcb::RSP, fields[field::REGISTERS + RSP]);
            self.set(vmcb::RIP, fields[field::RIP]);
            self.set(vmcb::RFLAGS, fields[field::RFLAGS] & 0x3f_7fd5 | 2);
            for (n, segment) in [vmcb::ES, vmcb::CS, vmcb::SS, vmcb::DS].into_iter().enumerate() {
                let start = fields[field::SEGMENTS + n];
                if start != self.get(segment + 8) {
                    self.set(segment + 8, start);
                    // In 16-bit mode the guest sees its start in the register itself.
                    let selector = (self.own + segment) as *mut u16;
                    unsafe { selector.write_volatile((start >> 4) as u16) };
                }
            }
            unsafe { guest_enter(&raw mut fields[field::REGISTERS], self.own, self.own + VECTORS) };
            self.stops += 1;
            self.set32(vmcb::FORGET, 0);
            fields[field::REGISTERS + RAX] = self.get(vmcb::RAX);
            fields[field::REGISTERS + RSP] = self.get(vmcb::RSP);
            fields[field::RIP] = self.get(vmcb::RIP);
            fields[field::RFLAGS] = self.get(vmcb::RFLAGS);
            for (n, segment) in [vmcb::ES, vmcb::CS, vmcb::SS, vmcb::DS].into_iter().enumerate() {
                fields[field::SEGMENTS + n] = self.get(segment + 8);
            }
            // What this stop cut off has to come again.
            let cut_off = self.get(vmcb::CUT_OFF);
            if cut_off & VALID != 0 {
                self.event = cut_off;
            }
            self.stopped(fields, data);
        }
        self.tell(fields);
    }

    /// Skips an instruction that was done here.
    fn skip(&mut self, fields: &mut Fields, bytes: u64) {
        fields[field::RIP] = fields[field::RIP].wrapping_add(bytes);
        self.set(vmcb::SHADOW, 0);
    }

    /// Deals with what stopped the guest, or says so in the block.
    fn stopped(&mut self, fields: &mut Fields, data: &mut [u8; DATA]) {
        let reason = self.get(vmcb::REASON);
        match reason {
            0x60 => fields[field::WHY] = why::TICK,
            0x64 => fields[field::WHY] = why::READY,
            0x72 => self.cpuid(fields),
            0x76 => self.skip(fields, 2), // invd would throw away what we have written
            0x78 => {
                self.skip(fields, 1);
                fields[field::WHY] = why::HALT;
            }
            0x7b => self.port(fields, data),
            0x7c => self.special(fields),
            0x7f => fields[field::WHY] = why::CRASH,
            0x81 if self.get(vmcb::CR0) & 1 == 0 => {
                fields[field::WHY] = why::BIOS;
                fields[field::PLACE] = self.get(vmcb::CS + 8) + fields[field::RIP];
                self.skip(fields, 3);
            }
            0x7a | 0x80..=0x8d => self.refuse(UNKNOWN_INSTRUCTION),
            0x400 => {
                fields[field::WHY] = why::MEMORY;
                fields[field::PLACE] = self.get(vmcb::INFO_2);
            }
            _ => {
                fields[field::WHY] = why::UNKNOWN;
                fields[field::VALUE] = reason;
            }
        }
    }

    /// Gives the guest what it asked for with the last stop.
    fn answer(&mut self, fields: &mut Fields, data: &mut [u8; DATA]) -> Result<(), u64> {
        match core::mem::replace(&mut self.asked, Asked::Nothing) {
            Asked::Nothing => {}
            Asked::One { size, next } => {
                let mask = (1 << (8 * size)) - 1;
                let rax = fields[field::REGISTERS + RAX];
                // Writing the lower half of a register clears the other one.
                let kept = if size == 4 { 0 } else { rax & !mask };
                fields[field::REGISTERS + RAX] = kept | fields[field::VALUE] & mask;
                fields[field::RIP] = next;
            }
            Asked::Row(row) => {
                self.move_row(row.address, &mut data[..row.bytes as usize], true)?;
                row.done(fields);
            }
        }
        Ok(())
    }

    /// The guest uses a port.
    fn port(&mut self, fields: &mut Fields, data: &mut [u8; DATA]) {
        let info = self.get(vmcb::INFO);
        let (reads, size, next) = (info & 1 != 0, info >> 4 & 7, self.get(vmcb::INFO_2));
        self.set(vmcb::SHADOW, 0);
        fields[field::PORT] = info >> 16 & 0xffff;
        fields[field::SIZE] = size;
        fields[field::WHY] = if reads { why::IN } else { why::OUT };
        if info & 4 == 0 {
            if reads {
                self.asked = Asked::One { size, next };
            } else {
                fields[field::VALUE] = fields[field::REGISTERS + RAX] & ((1 << (8 * size)) - 1);
                fields[field::RIP] = next;
            }
            return;
        }

        // How much of the registers counts depends on the size of addresses.
        let mask = if info & 0x200 != 0 { u64::MAX } else if info & 0x100 != 0 { 0xffff_ffff } else { 0xffff };
        let registers = &fields[field::REGISTERS..];
        let (pointer, segment) =
            if reads { (RDI, vmcb::ES) } else { (RSI, vmcb::ES + (info >> 10 & 7) * 16) };
        // In 64-bit mode only fs and gs have a start that counts.
        let start = if mask == u64::MAX && segment < 0x440 { 0 } else { self.get(segment + 8) };
        let repeats = info & 8 != 0;
        let left = if repeats { registers[RCX] & mask } else { 1 };
        if left == 0 {
            fields[field::WHY] = 0;
            fields[field::RIP] = next;
            return;
        }
        let at = registers[pointer] & mask;
        let down = fields[field::RFLAGS] & 0x400 != 0;
        // As many as fit in the buffer, and one at a time if they go down or around the end.
        let most = if down || at.checked_add(DATA as u64).is_none_or(|end| end > mask) { 1 } else { DATA as u64 / size };
        let times = left.min(most);
        let keep = |old: u64, new: u64| if mask == 0xffff_ffff { new & mask } else { old & !mask | new & mask };
        let moved = times * size;
        let after = if down { at.wrapping_sub(moved) } else { at.wrapping_add(moved) };
        let row = Row {
            address: start.wrapping_add(at),
            bytes: moved,
            pointer,
            pointer_after: keep(registers[pointer], after),
            count_after: if repeats { keep(registers[RCX], left - times) } else { registers[RCX] },
            next: if left == times { next } else { fields[field::RIP] },
        };
        fields[field::TIMES] = times;
        if reads {
            self.asked = Asked::Row(row);
        } else if let Err(place) = self.move_row(row.address, &mut data[..moved as usize], false) {
            (fields[field::WHY], fields[field::PLACE]) = (why::MEMORY, place);
        } else {
            fields[field::COUNT] = moved;
            row.done(fields);
        }
    }

    /// The guest asks what its processor can do: what the real one can, except for what would need
    /// more help from us.
    fn cpuid(&mut self, fields: &mut Fields) {
        let leaf = fields[field::REGISTERS + RAX] as u32;
        let real = __cpuid_count(leaf, fields[field::REGISTERS + RCX] as u32);
        let without = |value: u32, bits: &[u32]| bits.iter().fold(value, |value, bit| value & !(1 << bit));
        let [mut a, mut b, mut c, mut d] = [real.eax, real.ebx, real.ecx, real.edx];
        match leaf {
            1 => {
                // monitor, fma, x2apic, xsave, osxsave, avx, f16c, and that this is a virtual PC
                c = without(c, &[3, 12, 21, 26, 27, 28, 29, 31]);
                // the local interrupt controller, memory types, machine checks
                d = without(d, &[7, 9, 12, 14]);
            }
            7 => [a, b, c, d] = [0, without(b, &[5, 16, 17, 28, 30, 31]), 0, 0],
            0xd | 0x8000_000a | 0x4000_0000..=0x7fff_ffff => [a, b, c, d] = [0; 4],
            0x8000_0001 => c = without(c, &[2, 11, 15, 16]),
            _ => {}
        }
        for (register, value) in [(RAX, a), (RBX, b), (RCX, c), (RDX, d)] {
            fields[field::REGISTERS + register] = value.into();
        }
        self.skip(fields, 2);
    }

    /// The guest reads or writes a special register.
    fn special(&mut self, fields: &mut Fields) {
        let writes = self.get(vmcb::INFO) == 1;
        let registers = &mut fields[field::REGISTERS..];
        let number = registers[RCX] as u32;
        let value = registers[RDX] << 32 | registers[RAX] & 0xffff_ffff;
        let efer = self.get(vmcb::EFER);
        if writes {
            let paging = self.get(vmcb::CR0) >> 31 & 1 != 0;
            match number {
                EFER if value & !0xd01 != 0 || paging && (value ^ efer) & 0x100 != 0 => {
                    return self.refuse(NOT_ALLOWED);
                }
                EFER => self.set(vmcb::EFER, value & !0x400 | efer & 0x400 | SVME),
                0x277 if value.to_le_bytes().iter().any(|&kind| kind > 7 || kind == 2 || kind == 3) => {
                    return self.refuse(NOT_ALLOWED);
                }
                0x277 => self.set(vmcb::PAT, value),
                0x10 | 0x1b | 0x8b => {}
                _ => return self.refuse(NOT_ALLOWED),
            }
        } else {
            let value = match number {
                EFER => efer & !SVME,
                0x277 => self.get(vmcb::PAT),
                0x10 => unsafe { _rdtsc() },
                0x1b | 0x8b | 0xfe => 0,
                _ => return self.refuse(NOT_ALLOWED),
            };
            registers[RAX] = value & 0xffff_ffff;
            registers[RDX] = value >> 32;
        }
        self.skip(fields, 2);
    }
}

impl Row {
    fn done(&self, fields: &mut Fields) {
        fields[field::REGISTERS + self.pointer] = self.pointer_after;
        fields[field::REGISTERS + RCX] = self.count_after;
        fields[field::RIP] = self.next;
    }
}
