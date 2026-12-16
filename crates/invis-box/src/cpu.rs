//! Ports, the interrupt table, the clock and random numbers: what comes with the processor
//! and the PC around it.

use core::arch::asm;
use core::arch::x86_64::{__cpuid, _rdtsc};
use core::ptr::addr_of_mut;

pub fn out8(port: u16, value: u8) {
    unsafe { asm!("out dx, al", in("dx") port, in("al") value, options(nostack, preserves_flags)) }
}
pub fn out16(port: u16, value: u16) {
    unsafe { asm!("out dx, ax", in("dx") port, in("ax") value, options(nostack, preserves_flags)) }
}
pub fn out32(port: u16, value: u32) {
    unsafe { asm!("out dx, eax", in("dx") port, in("eax") value, options(nostack, preserves_flags)) }
}
pub fn in16(port: u16) -> u16 {
    let value;
    unsafe { asm!("in ax, dx", in("dx") port, out("ax") value, options(nostack, preserves_flags)) }
    value
}
pub fn in8(port: u16) -> u8 {
    let value;
    unsafe { asm!("in al, dx", in("dx") port, out("al") value, options(nostack, preserves_flags)) }
    value
}
pub fn in32(port: u16) -> u32 {
    let value;
    unsafe { asm!("in eax, dx", in("dx") port, out("eax") value, options(nostack, preserves_flags)) }
    value
}

/// Fills `data`, a whole number of 16-bit words, from a port.
pub fn in_words(port: u16, data: &mut [u8]) {
    unsafe {
        asm!("rep insw", in("dx") port, inout("rdi") data.as_mut_ptr() => _,
            inout("rcx") data.len() / 2 => _, options(nostack, preserves_flags));
    }
}
pub fn out_words(port: u16, data: &[u8]) {
    unsafe {
        asm!("rep outsw", in("dx") port, inout("rsi") data.as_ptr() => _,
            inout("rcx") data.len() / 2 => _, options(nostack, preserves_flags));
    }
}

/// A register of a device on the PCI bus.
pub fn pci(device: u32, register: u32) -> u32 {
    out32(0xcf8, 1 << 31 | device << 11 | register);
    in32(0xcfc)
}

/// The device with this number, its maker in the lower half.
pub fn pci_find(number: u32) -> Option<u32> {
    (0..32).find(|&device| pci(device, 0) == number)
}

/// Lets the processor cache memory that boot.rs took for a device's registers: a display's
/// pixels are ordinary memory, and far faster that way.
pub fn cache(address: usize, len: usize) {
    for page in address >> 21..(address + len).div_ceil(1 << 21) {
        let entry = (0x3000 + 8 * page) as *mut u64;
        unsafe { entry.write_volatile(entry.read_volatile() & !0x18) };
    }
    unsafe { asm!("mov {0}, cr3", "mov cr3, {0}", out(reg) _, options(nostack, preserves_flags)) };
}

unsafe extern "C" {
    static fault_stubs: u8;
    static interrupt_stub: u8;
}

/// Where the processor goes for each trap (0-31) and interrupt (32-47).
static mut IDT: [[u64; 2]; 48] = [[0; 2]; 48];

/// Interrupts a second from the timer, which wakes a sleeping processor.
const TICKS: u32 = 1000;
const PIT_HZ: u32 = 1_193_182;

/// Interrupts are only let through in `sleep`, and do nothing but end it.
pub fn interrupts_init() {
    let idt = addr_of_mut!(IDT);
    for vector in 0..48 {
        let stub = if vector < 32 {
            &raw const fault_stubs as u64 + 16 * vector as u64
        } else {
            &raw const interrupt_stub as u64
        };
        let gate = stub & 0xffff | 8 << 16 | 0x8e00 << 32 | (stub >> 16 & 0xffff) << 48;
        unsafe { (*idt)[vector] = [gate, stub >> 32] };
    }
    #[repr(C, packed)]
    struct Pointer(u16, u64);
    let pointer = Pointer((size_of::<[[u64; 2]; 48]>() - 1) as u16, idt as u64);
    unsafe { asm!("lidt [{}]", in(reg) &pointer, options(nostack)) };
    // Both interrupt controllers: interrupts 0-15 become 32-47. Only the timer and the keyboard.
    for (port, value) in [
        (0x20, 0x11), (0xa0, 0x11), (0x21, 32), (0xa1, 40), (0x21, 4), (0xa1, 2), (0x21, 1),
        (0xa1, 1), (0x21, 0xfc), (0xa1, 0xff),
    ] {
        out8(port, value);
    }
    let divisor = PIT_HZ / TICKS;
    out8(0x43, 0x34);
    out8(0x40, divisor as u8);
    out8(0x40, (divisor >> 8) as u8);
}

/// Waits for an interrupt: at most a thousandth of a second.
pub fn sleep() {
    unsafe { asm!("sti", "hlt", "cli") }
}

pub fn stop() -> ! {
    loop {
        unsafe { asm!("cli", "hlt") }
    }
}

/// The processor's cycle counter, and how fast it runs.
#[derive(Clone, Copy)]
pub struct Clock {
    start: u64,
    /// Nanoseconds per cycle, times 2^32.
    scale: u64,
}

impl Clock {
    /// Measures the counter against the PC's timer for 50 ms.
    pub fn new() -> Self {
        let count = (PIT_HZ / 20) as u16;
        out8(0x61, in8(0x61) & !2 | 1); // timer 2 runs, without the speaker
        out8(0x43, 0xb0);
        out8(0x42, count as u8);
        out8(0x42, (count >> 8) as u8);
        let start = unsafe { _rdtsc() };
        while in8(0x61) & 0x20 == 0 {}
        let cycles = unsafe { _rdtsc() } - start;
        Clock { start, scale: (50_000_000 << 32) / cycles.max(1) }
    }

    pub fn now(&self) -> u64 {
        let cycles = unsafe { _rdtsc() }.wrapping_sub(self.start);
        (u128::from(cycles) * u128::from(self.scale) >> 32) as u64
    }
}

fn cmos(register: u8) -> u8 {
    out8(0x70, register);
    in8(0x71)
}

/// Bytes of memory, if there are more than 16 MiB.
pub fn memory_size() -> u64 {
    let above = u64::from(cmos(0x35)) << 8 | u64::from(cmos(0x34));
    (above << 16) + (16 << 20)
}

/// Seconds since 1970, from the battery clock, which must hold UTC.
pub fn real_time() -> u64 {
    let read = || {
        while cmos(0x0a) & 0x80 != 0 {} // it is changing
        [0, 2, 4, 7, 8, 9].map(cmos)
    };
    let mut fields = read();
    loop {
        let again = read();
        if again == fields {
            break;
        }
        fields = again;
    }
    let format = cmos(0x0b);
    let afternoon = format & 2 == 0 && fields[2] & 0x80 != 0;
    fields[2] &= 0x7f;
    if format & 4 == 0 {
        fields = fields.map(|field| (field >> 4) * 10 + (field & 15));
    }
    if format & 2 == 0 {
        fields[2] = fields[2] % 12 + 12 * u8::from(afternoon);
    }
    let [second, minute, hour, day, month, year] = fields.map(u64::from);
    // Days before this one, counting years from March so that a leap day comes last.
    let (year, month) = if month > 2 { (2000 + year, month - 3) } else { (1999 + year, month + 9) };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    (days - 719_468) * 86_400 + hour * 3600 + minute * 60 + second
}

/// 64 random bits from the processor, or None if it can't give any: never a guess.
pub fn random() -> Option<u64> {
    if __cpuid(1).ecx >> 30 & 1 == 0 {
        return None;
    }
    for _ in 0..100 {
        let (value, good): (u64, u8);
        unsafe { asm!("rdrand {}", "setc {}", out(reg) value, out(reg_byte) good, options(nostack)) };
        // Some processors have said all ones for ever after waking up.
        if good == 1 && value != u64::MAX {
            return Some(value);
        }
    }
    None
}

/// Turns VirtualBox's machine off.
pub fn power_off() -> ! {
    out16(0x4004, 0x3400);
    stop()
}

/// Starts the PC again, through the keyboard controller.
pub fn reset() -> ! {
    out8(0x64, 0xfe);
    stop()
}
