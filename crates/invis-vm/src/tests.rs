extern crate std;
use super::*;
use invis_isa::{LABEL_DIGITS, Operand, encode_number, encode_opcode, opcode};
use std::{vec, vec::Vec};

/// Encodes one instruction. Labels get their full 11 digits, as the assembler does.
fn ins(code: u8, args: &[u64]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_opcode(code, |g| out.push(g));
    let kinds = opcode(code).unwrap().operands;
    assert_eq!(kinds.len(), args.len());
    for (kind, &arg) in kinds.iter().zip(args) {
        match kind {
            Operand::Reg => out.push(arg as u8),
            Operand::Num => encode_number(arg, 0, |g| out.push(g)),
            Operand::Label => encode_number(arg, LABEL_DIGITS, |g| out.push(g)),
        }
    }
    out
}

fn program(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.concat()
}

#[derive(Default)]
struct Host {
    output: Vec<u8>,
    events: Vec<(u64, Event)>,
    /// Console input, offered once the machine has been idle.
    typed: Vec<u8>,
    offered: bool,
    /// Disk 0.
    disk: Vec<[u8; BLOCK_SIZE]>,
}

impl Devices for Host {
    fn read(&mut self, register: u64) -> Option<u64> {
        match register {
            device::CONSOLE => Some(if self.typed.is_empty() { u64::MAX } else { self.typed.remove(0).into() }),
            device::CONSOLE_STATUS => Some((self.offered && !self.typed.is_empty()).into()),
            _ => None,
        }
    }
    fn interrupts(&mut self, _time: u64) -> u64 {
        ((self.offered && !self.typed.is_empty()) as u64) << CONSOLE_IRQ
    }
    fn idle(&mut self, _: Option<u64>) -> bool {
        self.offered = true;
        !self.typed.is_empty()
    }
    fn write(&mut self, register: u64, value: u64) -> Option<()> {
        (register == 0).then(|| self.output.push(value as u8))
    }
    fn read_block(&mut self, disk: u64, block: u64, data: &mut [u8; BLOCK_SIZE]) -> Option<bool> {
        *data = *self.disk.get(block as usize).filter(|_| disk == 0)?;
        Some(true)
    }
    fn write_block(&mut self, disk: u64, block: u64, data: &[u8; BLOCK_SIZE]) -> Option<bool> {
        *self.disk.get_mut(block as usize).filter(|_| disk == 0)? = *data;
        Some(true)
    }
    fn event(&mut self, time: u64, event: Event) {
        self.events.push((time, event));
    }
}

const K: u64 = KERNEL_BASE;

fn cache() -> &'static mut Cache {
    // SAFETY: all zero bytes is a valid cache.
    std::boxed::Box::leak(unsafe { std::boxed::Box::new_zeroed().assume_init() })
}

fn put(memory: &mut [u8], at: u64, value: u64) {
    memory[at as usize..at as usize + 8].copy_from_slice(&value.to_le_bytes());
}

fn get(memory: &[u8], at: u64) -> u64 {
    u64::from_le_bytes(memory[at as usize..at as usize + 8].try_into().unwrap())
}

/// Builds page tables at physical 0x10000 upwards that map `va` to `frame`.
fn map(memory: &mut [u8], va: u64, frame: u64, permissions: u64) -> u64 {
    let root = 0x10000;
    let mut table = root;
    for (level, shift) in [39, 30, 21].into_iter().enumerate() {
        let at = entry_address(table, va, shift);
        if get(memory, at) & page::PRESENT == 0 {
            put(memory, at, root + 0x1000 * (level as u64 + 1) | page::PRESENT);
        }
        table = get(memory, at) & page::FRAME;
    }
    put(memory, entry_address(table, va, 12), frame | permissions | page::PRESENT);
    root
}

#[test]
fn kernel_window_reaches_physical_memory() {
    let mut memory = vec![0; 0x40000];
    let code = program(&[
        ins(op::LIT, &[1, K + 0x30000]),
        ins(op::LIT, &[2, 0x1234]),
        ins(op::STORE64, &[1, 8, 2]),
        ins(op::HALT, &[0]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    vm.pc = K; // the same code, through the window
    assert_eq!(vm.run(&mut Host::default()), Ok(0));
    assert_eq!(get(&memory, 0x30008), 0x1234);
}

#[test]
fn addresses_with_high_bits_fault() {
    let mut memory = vec![0; 0x1000];
    let mut vm = Vm::new(&mut memory, cache());
    assert_eq!(vm.load(1 << 48, 1), Err(Trap::MemoryFault(1 << 48, Access::Read)));
    assert_eq!(vm.load(K + 0x1000, 1), Err(Trap::MemoryFault(K + 0x1000, Access::Read)));
    assert_eq!(vm.load(K + 0xffc, 8), Err(Trap::MemoryFault(K + 0x1000, Access::Read)));
}

#[test]
fn page_tables_translate_and_protect() {
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x7000_0000_0000, 0x30000, page::USER | page::WRITE);
    map(&mut memory, 0x5000, 0x31000, page::USER);
    let mut vm = Vm::new(&mut memory, cache());
    vm.control[control::PAGE_TABLE] = table;
    vm.ring = USER_RING;
    vm.store(0x7000_0000_0010, 8, 99).unwrap();
    assert_eq!(vm.load(0x7000_0000_0010, 8), Ok(99));
    assert_eq!(vm.store(0x5000, 1, 1), Err(Trap::MemoryFault(0x5000, Access::Write)));
    assert_eq!(vm.load(0x6000, 1), Err(Trap::MemoryFault(0x6000, Access::Read)));
    assert_eq!(vm.load(K, 1), Err(Trap::MemoryFault(K, Access::Read)));
    // Execute needs its own permission.
    assert_eq!(vm.fetch_in(0x5000, USER_RING).err(), Some(Trap::MemoryFault(0x5000, Access::Execute)));
    // A load across two pages needs both.
    assert_eq!(vm.load(0x5ffc, 8), Err(Trap::MemoryFault(0x6000, Access::Read)));
    assert_eq!(get(vm.memory, 0x30010), 99);
}

/// A kernel at K + 0 that sets up a user program at virtual 0x1000 (frame 0x20000)
/// and runs it, after running `extra`. Every trap and interrupt handler is at
/// K + 0x8000 and halts with the cause. Returns memory and the context block.
fn user_machine(user: &[u8], extra: &[Vec<u8>]) -> (Vec<u8>, u64) {
    let mut memory = vec![0; 0x40000];
    memory[0x20000..0x20000 + user.len()].copy_from_slice(user);
    let table = map(&mut memory, 0x1000, 0x20000, page::USER | page::EXECUTE | page::WRITE);
    let block = K + 0x38000;
    let mut kernel = program(&[
        ins(op::LIT, &[1, block]),
        ins(op::LIT, &[2, 0x1000]),
        ins(op::LIT, &[3, 0x2000]),
        ins(op::LIT, &[4, table]),
        ins(op::SPAWN, &[1, 2, 3, 4]),
        ins(op::LIT, &[5, K + 0x3f000]),
        ins(op::SET_CONTROL, &[control::KERNEL_STACK as u64, 5]),
        ins(op::LIT, &[6, K + 0x8000]),
    ]);
    for cause in 0..cause::COUNT {
        kernel.extend(ins(op::LIT, &[7, cause]));
        kernel.extend(ins(op::SET_TRAP_HANDLER, &[7, 6]));
    }
    kernel.extend(ins(op::CLEAR, &[7]));
    kernel.extend(ins(op::SET_IRQ_HANDLER, &[7, 6]));
    kernel.extend(extra.concat());
    kernel.extend(ins(op::CONTEXT_RESTORE, &[1]));
    let handler = program(&[ins(op::GET_CONTROL, &[0, control::CAUSE as u64]), ins(op::HALT, &[0])]);
    memory[..kernel.len()].copy_from_slice(&kernel);
    memory[0x8000..0x8000 + handler.len()].copy_from_slice(&handler);
    (memory, block)
}

#[test]
fn privileged_instructions_trap_in_user_mode() {
    let (mut memory, block) = user_machine(&ins(op::HALT, &[0]), &[]);
    let mut vm = Vm::new(&mut memory, cache());
    vm.pc = K;
    assert_eq!(vm.run(&mut Host::default()), Ok(cause::PRIVILEGED));
    assert_eq!(vm.ring, KERNEL_RING);
    assert_eq!(vm.sp, K + 0x3f000);
    assert_eq!(get(&memory, block - K + context::PC), 0x1000);
    assert_eq!(get(&memory, block - K + context::RING), USER_RING);
}

#[test]
fn memory_faults_report_address_and_access() {
    let user = program(&[ins(op::LIT, &[1, 0x9000]), ins(op::STORE8, &[1, 3, 1])]);
    let (mut memory, _) = user_machine(&user, &[]);
    let mut vm = Vm::new(&mut memory, cache());
    vm.pc = K;
    assert_eq!(vm.run(&mut Host::default()), Ok(cause::MEMORY));
    assert_eq!(vm.control[control::FAULT_ADDRESS], 0x9003);
    assert_eq!(vm.control[control::FAULT_ACCESS], Access::Write as u64);
}

#[test]
fn syscall_saves_the_next_instruction() {
    let user = program(&[ins(op::LIT, &[9, 77]), ins(op::SYSCALL, &[])]);
    let (mut memory, block) = user_machine(&user, &[]);
    let mut vm = Vm::new(&mut memory, cache());
    vm.pc = K;
    assert_eq!(vm.run(&mut Host::default()), Ok(cause::SYSCALL));
    assert_eq!(get(&memory, block - K + context::PC), 0x1000 + user.len() as u64);
    assert_eq!(get(&memory, block - K + 8 * 9), 77);
}

#[test]
fn the_timer_interrupts_a_user_loop() {
    let user = program(&[ins(op::JMP, &[0x1000])]);
    let timer = program(&[ins(op::LIT, &[8, 50 * DETERMINISTIC_STEP]), ins(op::TIMER_SET, &[8]), ins(op::IRQ_ENABLE, &[])]);
    let (mut memory, _) = user_machine(&user, &[timer]);
    let mut vm = Vm::new(&mut memory, cache());
    vm.pc = K;
    let mut host = Host::default();
    assert_eq!(vm.run(&mut host), Ok(cause::INTERRUPT + TIMER_IRQ));
    assert_eq!(vm.control[control::PENDING], 1);
    let [(left, Event::Leave { pc: 0x1000, .. }), (entered, Event::Enter { cause, pc: 0x1000 })] =
        host.events[..]
    else {
        panic!("{:?}", host.events);
    };
    assert_eq!(cause, cause::INTERRUPT);
    assert!(entered >= left + 45 * DETERMINISTIC_STEP);
}

#[test]
fn yield_enters_the_timer_handler() {
    let (mut memory, _) = user_machine(&ins(op::YIELD, &[]), &[]);
    let mut vm = Vm::new(&mut memory, cache());
    vm.pc = K;
    assert_eq!(vm.run(&mut Host::default()), Ok(cause::INTERRUPT + TIMER_IRQ));
}

#[test]
fn map_page_needs_every_table_level() {
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x1000, 0x20000, page::USER);
    let code = program(&[
        ins(op::LIT, &[1, table]),
        ins(op::LIT, &[2, 0x3000]),
        ins(op::LIT, &[3, 0x21000]),
        ins(op::LIT, &[4, page::USER | page::WRITE | 0x200 | page::PRESENT]),
        ins(op::MAP_PAGE, &[1, 2, 3, 4]),
        ins(op::GETFLAGS, &[10]),
        ins(op::LIT, &[2, 0x4000_0000]),
        ins(op::MAP_PAGE, &[1, 2, 3, 4]),
        ins(op::GETFLAGS, &[11]),
        ins(op::LIT, &[2, 0x3000]),
        ins(op::LIT, &[4, page::USER]),
        ins(op::SET_PERMISSIONS, &[1, 2, 4]),
        ins(op::HALT, &[0]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    assert_eq!(vm.run(&mut Host::default()), Ok(0));
    assert_eq!(vm.registers[10] & ZERO, ZERO);
    assert_eq!(vm.registers[11] & ZERO, 0);
    vm.control[control::PAGE_TABLE] = table;
    assert_eq!(vm.translate(0x3008, Access::Read, USER_RING), Ok(0x21008));
    assert!(vm.translate(0x3008, Access::Write, USER_RING).is_err());
}

#[test]
fn frames_come_from_the_bitmap() {
    let mut memory = vec![0; 0x2000];
    memory[0x1000] = 0xff;
    memory[0x1001] = 0b0000_0111;
    let code = program(&[
        ins(op::LIT, &[1, 0x1000]),
        ins(op::LIT, &[2, 12]),
        ins(op::ALLOC_PHYS, &[3, 1, 2]),
        ins(op::ALLOC_PHYS, &[4, 1, 2]),
        ins(op::LIT, &[5, 9 * PAGE_SIZE]),
        ins(op::FREE_PHYS, &[5, 1]),
        ins(op::HALT, &[0]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    assert_eq!(vm.run(&mut Host::default()), Ok(0));
    assert_eq!(vm.registers[3], 11 * PAGE_SIZE);
    assert_eq!(vm.flags & ZERO, 0); // the second found no free frame below 12
    assert_eq!(memory[0x1001], 0b0000_1101);
}

#[test]
fn context_blocks_save_and_restore_everything() {
    let mut memory = vec![0; 0x2000];
    let code = program(&[
        ins(op::LIT, &[1, 0x1800]),
        ins(op::LIT, &[7, 42]),
        ins(op::CONTEXT_SAVE, &[1, 0x500]),
        ins(op::LIT, &[7, 0]),
        ins(op::CONTEXT_RESTORE, &[1]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    memory[0x500..0x500 + 3].copy_from_slice(&ins(op::HALT, &[7]));
    let mut vm = Vm::new(&mut memory, cache());
    assert_eq!(vm.run(&mut Host::default()), Ok(42));
    assert_eq!(vm.control[control::CONTEXT], 0x1800);
}

#[test]
fn load_module_decodes_text() {
    let text: std::string::String =
        [5u8, 80, 0].iter().flat_map(|&g| invis_isa::group_chars(g)).chain(['x']).collect();
    let mut memory = vec![0; 0x2000];
    memory[0x1000..0x1000 + text.len()].copy_from_slice(text.as_bytes());
    let code = program(&[
        ins(op::LIT, &[2, 0x1800]),
        ins(op::LIT, &[3, 0x1000]),
        ins(op::LIT, &[4, text.len() as u64]),
        ins(op::LOAD_MODULE, &[1, 2, 3, 4]),
        ins(op::HALT, &[0]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    assert_eq!(vm.run(&mut Host::default()), Ok(0));
    assert_eq!((vm.registers[1], vm.flags & ZERO), (3, ZERO));
    assert_eq!(memory[0x1800..0x1803], [5, 80, 0]);
}

#[test]
fn wait_irq_without_a_timer_stops() {
    let mut memory = vec![0; 0x100];
    let code = ins(op::WAIT_IRQ, &[]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    assert_eq!(vm.run(&mut Host::default()), Err(Trap::Deadlock));
}

#[test]
fn boot_lists_modules() {
    let mut memory = vec![0; 0x10000];
    let mut vm = Vm::new(&mut memory, cache());
    let text: std::string::String = [60u8].iter().flat_map(|&g| invis_isa::group_chars(g)).collect();
    let modules = [Module { name: b"/bin/x", text: b"abc" }, Module { name: b"", text: b"de" }];
    vm.boot(&text, &modules).unwrap();
    let info = vm.registers[1];
    assert_eq!(info, 0x1000);
    assert_eq!(get(&memory, info + boot::MEMORY_SIZE), 0x10000);
    assert_eq!(get(&memory, info + boot::MODULES), 2);
    let second = info + boot::LIST + boot::ENTRY_SIZE;
    assert_eq!(get(&memory, info + boot::LIST), 0x2000);
    assert_eq!(get(&memory, info + boot::LIST + 8), 3);
    assert_eq!(get(&memory, info + boot::LIST + 16), 0x2003);
    assert_eq!(get(&memory, info + boot::LIST + 24), 6);
    assert_eq!((get(&memory, second), get(&memory, second + 8)), (0x3000, 2));
    assert_eq!(get(&memory, second + 24), 0);
    assert_eq!(get(&memory, info + boot::FREE), 0x4000);
    assert_eq!(&memory[0x2000..0x2009], b"abc/bin/x");
}

#[test]
fn idle_input_wakes_wait_irq() {
    let mut memory = vec![0; 0x100];
    let mut code = ins(op::WAIT_IRQ, &[]);
    code.extend(ins(op::GET_CONTROL, &[1, control::PENDING as u64]));
    code.extend(ins(op::LIT, &[2, device::CONSOLE as u64]));
    code.extend(ins(op::IN, &[3, 2]));
    code.extend(ins(op::HALT, &[1]));
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    let mut host = Host { typed: b"x".to_vec(), ..Host::default() };
    assert_eq!(vm.run(&mut host), Ok(1 << CONSOLE_IRQ));
    assert_eq!(vm.registers[3], b'x'.into());
}

#[test]
fn disk_blocks_move_and_interrupt() {
    let mut memory = vec![0; 0x4000];
    memory[0x1000] = 7;
    let code = program(&[
        ins(op::CLEAR, &[1]),
        ins(op::LIT, &[2, 1]),
        ins(op::LIT, &[3, 0x1000]),
        ins(op::WRITE_BLOCK, &[1, 2, 3]),
        ins(op::GETFLAGS, &[10]),
        ins(op::GET_CONTROL, &[11, control::DISK as u64]),
        ins(op::READ_BLOCK, &[1, 2, 3]), // refused: one transfer at a time
        ins(op::GETFLAGS, &[12]),
        ins(op::WAIT_IRQ, &[]),
        ins(op::GET_CONTROL, &[13, control::PENDING as u64]),
        ins(op::GET_CONTROL, &[14, control::DISK as u64]),
        ins(op::LIT, &[3, 0x2000]),
        ins(op::READ_BLOCK, &[1, 2, 3]),
        ins(op::LIT, &[2, 2]),
        ins(op::CLOCK_READ, &[15]),
        ins(op::HALT, &[0]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    let mut host = Host { disk: vec![[0; BLOCK_SIZE]; 2], ..Host::default() };
    assert_eq!(vm.run(&mut host), Ok(0));
    assert_eq!(host.disk[1][0], 7);
    assert_eq!((vm.registers[10] & ZERO, vm.registers[12] & ZERO), (ZERO, 0));
    assert_eq!((vm.registers[11], vm.registers[14]), (disk::BUSY, disk::DONE));
    assert_eq!(vm.registers[13], 1 << DISK_IRQ);
    assert!(vm.registers[15] >= DISK_TIME);
    assert_eq!(memory[0x2000], 7);
}

#[test]
fn disks_refuse_blocks_they_lack() {
    let mut memory = vec![0; 0x4000];
    let code = program(&[
        ins(op::CLEAR, &[1]),
        ins(op::LIT, &[2, 5]),
        ins(op::LIT, &[3, 0x1000]),
        ins(op::READ_BLOCK, &[1, 2, 3]),
        ins(op::GETFLAGS, &[4]),
        ins(op::HALT, &[4]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    let mut host = Host { disk: vec![[0; BLOCK_SIZE]; 2], ..Host::default() };
    assert_eq!(vm.run(&mut host).map(|flags| flags & ZERO), Ok(0));
}

#[test]
fn frames_move_between_memory_and_the_card() {
    struct Card(Vec<Vec<u8>>, Vec<u8>);
    impl Devices for Card {
        fn read(&mut self, _: u64) -> Option<u64> {
            None
        }
        fn write(&mut self, _: u64, _: u64) -> Option<()> {
            None
        }
        fn send_frame(&mut self, frame: &[u8]) -> bool {
            self.1 = frame.to_vec();
            true
        }
        fn receive_frame(&mut self, frame: &mut [u8; FRAME_SIZE]) -> Option<usize> {
            let next = self.0.pop()?;
            frame[..next.len()].copy_from_slice(&next);
            Some(next.len())
        }
    }
    let mut memory = vec![0; 0x4000];
    let code = program(&[
        ins(op::LIT, &[1, dma::NET_RECEIVE]),
        ins(op::LIT, &[2, 0x1000]),
        ins(op::LIT, &[3, 4]), // one byte less than there is
        ins(op::DMA_SETUP, &[1, 2, 3]),
        ins(op::GETFLAGS, &[10]),
        ins(op::LIT, &[4, dma::NET_SEND]),
        ins(op::LIT, &[5, 5]),
        ins(op::DMA_SETUP, &[4, 2, 5]),
        ins(op::GETFLAGS, &[11]),
        ins(op::DMA_SETUP, &[1, 2, 3]), // nothing more has arrived
        ins(op::GETFLAGS, &[12]),
        ins(op::LIT, &[5, FRAME_SIZE as u64 + 1]),
        ins(op::DMA_SETUP, &[4, 2, 5]), // too long
        ins(op::GETFLAGS, &[13]),
        ins(op::HALT, &[0]),
    ]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory, cache());
    let mut card = Card(vec![vec![1, 2, 3, 4, 5]], vec![]);
    vm.run(&mut card).unwrap();
    assert_eq!(card.1, [1, 2, 3, 4, 0]);
    let zero = |flags: u64| flags & 1;
    assert_eq!([10, 11, 12, 13].map(|r| zero(vm.registers[r])), [1, 1, 0, 0]);
}

#[test]
fn changed_code_is_decoded_again() {
    let mut memory = vec![0; 0x2000];
    // A loop whose second round runs what the first wrote: LIT r1, 7 becomes LIT r1, 8.
    let body = |n| ins(op::LIT, &[1, n]);
    let start = [ins(op::LIT, &[2, 2]), ins(op::LIT, &[3, 8]), ins(op::CLEAR, &[4])].concat();
    let at = start.len() as u64;
    let digit = at + body(7).iter().rposition(|&group| group == 7).unwrap() as u64;
    let code = [
        start,
        body(7),
        ins(op::ADD, &[4, 4, 1]),
        ins(op::LIT, &[5, digit]),
        ins(op::STORE8, &[5, 0, 3]),
        ins(op::LOOP, &[2, at]),
        ins(op::HALT, &[4]),
    ]
    .concat();
    memory[..code.len()].copy_from_slice(&code);
    assert_eq!(Vm::new(&mut memory, cache()).run(&mut Host::default()), Ok(15));
}

#[test]
fn changed_page_tables_count_at_once() {
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x5000, 0x20000, page::WRITE);
    let mut vm = Vm::new(&mut memory, cache());
    vm.set_page_table(table);
    vm.store(0x5000, 8, 1).unwrap();
    // The kernel writes the entry with a plain store, through its window.
    let entry = vm.leaf_entry(table, 0x5000).unwrap().unwrap();
    let old = vm.load(K + entry, 8).unwrap();
    vm.store(K + entry, 8, old & !page::FRAME | 0x21000).unwrap();
    assert_eq!(vm.load(0x5000, 8), Ok(0));
    vm.store(K + entry, 8, 0).unwrap();
    assert_eq!(vm.load(0x5000, 8), Err(Trap::MemoryFault(0x5000, Access::Read)));
}

/// A machine with a screen of 4 x 3 pixels, and a program's page at 0x5000 for a picture.
struct Display([u32; 12]);

impl Devices for Display {
    fn read(&mut self, _: u64) -> Option<u64> {
        None
    }
    fn write(&mut self, _: u64, _: u64) -> Option<()> {
        None
    }
    fn screen(&mut self) -> Option<Screen<'_>> {
        Some(Screen { pixels: &mut self.0, width: 4, height: 3 })
    }
}

/// Runs commands that lie at 0x4000, and returns the control registers about them if one failed.
fn draw(vm: &mut Vm, display: &mut Display, commands: &[[i64; 16]]) -> Result<(), [u64; 3]> {
    for (i, field) in commands.as_flattened().iter().enumerate() {
        vm.store(0x4000 + 8 * i as u64, 8, *field as u64).unwrap();
    }
    let worked = vm.draw(0x4000, 128 * commands.len() as u64, true, display);
    let [address, access, done] =
        [control::FAULT_ADDRESS, control::FAULT_ACCESS, control::DRAWN].map(|n| vm.control[n]);
    worked.then_some(()).ok_or([address, access, done])
}

#[test]
fn the_display_draws() {
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x4000, 0x20000, page::USER | page::WRITE);
    map(&mut memory, 0x5000, 0x21000, page::USER | page::WRITE);
    map(&mut memory, 0x6000, 0x22000, page::USER);
    let mut vm = Vm::new(&mut memory, cache());
    vm.set_page_table(table);
    let vm = &mut vm;
    let mut display = Display([0; 12]);
    let d = &mut display;

    // Filling, with a part outside the screen.
    assert_eq!(draw(vm, d, &[[1, 0, 0, 0, 2, -1, 9, 2, 0, 0, 0, 0, 0, 0xc80a14, 255, 0]]), Ok(()));
    assert_eq!(d.0, [0, 0, 0xc80a14, 0xc80a14, 0, 0, 0, 0, 0, 0, 0, 0]);
    // Half of one colour and half of another: 100 * 127/255 = 49.8, 200 * 128/255 = 100.4.
    d.0.fill(0x646464);
    assert_eq!(draw(vm, d, &[[1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0xc80064, 128, 0]]), Ok(()));
    assert_eq!(d.0[..2], [0x963264, 0x646464]);

    // A picture of 2 x 2 repeats, also to the left of its start.
    for (i, pixel) in [1, 2, 3, 0x8000_0004u32].into_iter().enumerate() {
        vm.store(0x5000 + 4 * i as u64, 4, pixel.into()).unwrap();
    }
    assert_eq!(draw(vm, d, &[[2, 0, 0, 0, 0, 0, 4, 3, 0x5000, 2, 2, -1, 0, 0, 255, 0]]), Ok(()));
    assert_eq!(d.0, [2, 1, 2, 1, 0x8000_0004, 3, 0x8000_0004, 3, 2, 1, 2, 1]);
    // With its own transparency: only the last pixel shows.
    d.0.fill(0);
    assert_eq!(draw(vm, d, &[[3, 0, 0, 0, 0, 0, 2, 2, 0x5000, 2, 2, 0, 0, 0, 255, 0]]), Ok(()));
    assert_eq!(d.0[..6], [0, 0, 0, 0, 0, 0x8000_0002]);
    // A shape in a colour: bytes 1, 0, 0, 0, 2...
    vm.store(0x5000, 4, 0xff00_80ff).unwrap();
    d.0.fill(0);
    assert_eq!(draw(vm, d, &[[4, 0, 0, 0, 0, 0, 4, 1, 0x5000, 4, 1, 0, 0, 0xff, 255, 0]]), Ok(()));
    assert_eq!(d.0[..5], [0xff, 0x80, 0, 0xff, 0]);

    // A picture moves over itself, down and up.
    for (from, to) in [(0, 1), (1, 0)] {
        for i in 0..12 {
            vm.store(0x5000 + 4 * i, 4, i).unwrap();
        }
        let copy = [2, 0x5000, 4, 3, 0, to, 4, 2, 0x5000, 4, 3, 0, from, 0, 255, 0];
        assert_eq!(draw(vm, d, &[copy]), Ok(()));
        let rows = [0, 1, 2].map(|row| vm.load(0x5000 + 16 * row, 4).unwrap());
        assert_eq!(rows, if to == 1 { [0, 0, 4] } else { [4, 8, 8] });
    }

    // What can't be done is not begun, and what came before it is done.
    d.0.fill(0);
    let fill = [1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 7, 255, 0];
    let into = |at| [1, at, 1024, 2, 0, 0, 1024, 2, 0, 0, 0, 0, 0, 7, 255, 0];
    assert_eq!(draw(vm, d, &[fill, into(0x6000)]), Err([0x6000, 1, 128]));
    assert_eq!(d.0[0], 7);
    assert_eq!(draw(vm, d, &[into(0x8000)]), Err([0x8000, 1, 0]));
    vm.store(0x5000, 4, 5).unwrap();
    assert_eq!(draw(vm, d, &[[1, 0x5000, 1024, 3, 0, 0, 1, 3, 0, 0, 0, 0, 0, 7, 255, 0]]), Err([0x6000, 1, 0]));
    assert_eq!(vm.load(0x5000, 4), Ok(5));
    let read = [2, 0, 0, 0, 0, 0, 4, 1, 0x7ffc, 4, 1, 0, 0, 0, 255, 0];
    assert_eq!(draw(vm, d, &[read]), Err([0x7ffc, 0, 0]));
    let kernel = [2, 0, 0, 0, 0, 0, 4, 1, K as i64, 4, 1, 0, 0, 0, 255, 0];
    assert_eq!(draw(vm, d, &[kernel]), Err([K, 0, 0]));
    for wrong in [
        [9, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 7, 255, 0],
        [1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 7, 256, 0],
        [1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 7, 255, 1],
        [1, 0, 0, 0, 0, 0, -1, 1, 0, 0, 0, 0, 0, 7, 255, 0],
        [1, 0, 0, 0, i64::MAX, 0, 1, 1, 0, 0, 0, 0, 0, 7, 255, 0],
        [1, 0x5000, 0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 7, 255, 0],
        [2, 0, 0, 0, 0, 0, 1, 1, 0x5000, 4097, 1, 0, 0, 0, 255, 0],
        [4, 0, 0, 0, 0, 0, 1, 1, 0, 4, 1, 0, 0, 0, 255, 0],
    ] {
        assert_eq!(draw(vm, d, &[wrong]), Err([0, 3, 0]), "{wrong:?}");
    }
    assert!(!vm.draw(0x4000, 100, true, d));

    // Stretched: each pixel takes what lies under its middle.
    for i in 0..4 {
        vm.store(0x5000 + 4 * i, 4, i + 1).unwrap();
    }
    let stretch = |x, y, width, height, from_x, from_y, part: i64| {
        [5, 0, 0, 0, x, y, width, height, 0x5000, 2, 2, from_x, from_y, 0, 255, part]
    };
    let part = |width: i64, height: i64| width | height << 32;
    assert_eq!(draw(vm, d, &[stretch(0, 0, 4, 3, 0, 0, part(2, 2))]), Ok(()));
    assert_eq!(d.0, [1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4]);
    // The same as working out each pixel by itself, also beyond the edges of both.
    for n in 0..2000i64 {
        let of = |by: i64, most: i64| n * by % 1009 % most;
        let (x, y, width, height) = (of(7, 13) - 6, of(11, 11) - 5, of(13, 14) + 1, of(17, 14) + 1);
        let (from_x, from_y, wide, high) = (of(19, 7) - 3, of(23, 7) - 3, of(29, 5) + 1, of(31, 5) + 1);
        d.0.fill(9);
        assert_eq!(draw(vm, d, &[stretch(x, y, width, height, from_x, from_y, part(wide, high))]), Ok(()));
        for (i, pixel) in d.0.iter().enumerate() {
            let (px, py) = (i as i64 % 4 - x, i as i64 / 4 - y);
            let there = (0..width).contains(&px) && (0..height).contains(&py);
            let sx = (from_x + (2 * px + 1) * wide / (2 * width)).rem_euclid(2);
            let sy = (from_y + (2 * py + 1) * high / (2 * height)).rem_euclid(2);
            assert_eq!(i64::from(*pixel), if there { 2 * sy + sx + 1 } else { 9 }, "{n}: {i}");
        }
    }
    // Not from the picture itself, and not without a size.
    let mut own = stretch(0, 0, 1, 1, 0, 0, part(1, 1));
    [own[1], own[2], own[3]] = [0x5000, 2, 2];
    for wrong in [own, stretch(0, 0, 1, 1, 0, 0, 0), stretch(0, 0, 1, 1, 0, 0, part(1, 4097))] {
        assert_eq!(draw(vm, d, &[wrong]), Err([0, 3, 0]), "{wrong:?}");
    }
    assert_eq!(vm.ring, KERNEL_RING);
}

#[test]
fn the_display_draws_triangles() {
    const LIST: u64 = 0x10000;
    const TO: u64 = 0x20000;
    const DEPTH: u64 = 0x30000;
    const TEXTURE: u64 = 0x40000;
    const WIDTH: usize = 64;
    const HEIGHT: usize = 48;
    const ONE_SIDED: u64 = 1 << 32;
    type Three = ([[f64; 6]; 3], u64);

    let mut memory = vec![0; 0x100000];
    let mut table = 0;
    for page in [0x4000].into_iter().chain((LIST..TEXTURE + 0x2000).step_by(0x1000)) {
        table = map(&mut memory, page, page + 0x40000, page::USER | page::WRITE);
    }
    let mut vm = Vm::new(&mut memory, cache());
    vm.set_page_table(table);
    let vm = &mut vm;
    let d = &mut Display([0; 12]);

    let put = |vm: &mut Vm, triangles: &[Three]| {
        for (i, (corners, colour)) in triangles.iter().enumerate() {
            let at = LIST + 152 * i as u64;
            for (n, value) in corners.as_flattened().iter().enumerate() {
                vm.store(at + 8 * n as u64, 8, value.to_bits()).unwrap();
            }
            vm.store(at + 144, 8, *colour).unwrap();
        }
    };
    let command = |count: usize, depth: u64, texture: u64, strength: i64| -> [i64; 16] {
        let (w, h) = (WIDTH as i64, HEIGHT as i64);
        let (texture, across) = (texture as i64, if texture == 0 { 0 } else { 32 });
        [7, TO as i64, w, h, 0, 0, w, h, texture, across, across, LIST as i64, count as i64, 0, strength, depth as i64]
    };
    let pixel = |vm: &mut Vm, x: usize, y: usize| vm.load(TO + 4 * (y * WIDTH + x) as u64, 4).unwrap() as u32;
    let clear = |vm: &mut Vm, d: &mut Display| {
        let (w, h) = (WIDTH as i64, HEIGHT as i64);
        for to in [TO, DEPTH] {
            assert_eq!(draw(vm, d, &[[1, to as i64, w, h, 0, 0, w, h, 0, 0, 0, 0, 0, 0, 255, 0]]), Ok(()));
        }
    };
    let at = |x: f64, y: f64, near: f64| [x, y, near, 0.0, 0.0, 1.0];

    // A fan around a point covers a square once, wherever that point is, and nothing around the square.
    for n in 0..60 {
        clear(vm, d);
        let (x, y) = (10.0 + f64::from(n * 7 % 40) + 0.5, 8.0 + f64::from(n * 5 % 30) + f64::from(n % 4) / 4.0);
        let square = [[10.0, 8.0], [50.0, 8.0], [50.5, 38.5], [10.0, 38.5]];
        let fan: Vec<Three> = (0..4)
            .map(|i| {
                let ([ax, ay], [bx, by]) = (square[i], square[(i + 1) % 4]);
                ([at(x, y, 0.5), at(ax, ay, 0.5), at(bx, by, 0.5)], 0x80_80_80)
            })
            .collect();
        put(vm, &fan);
        // Half the strength, so that a pixel that is drawn twice is brighter.
        assert_eq!(draw(vm, d, &[command(4, 0, 0, 128)]), Ok(()));
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let inside = px >= 10.0 && py >= 8.0 && py < 38.5 && px < 50.0;
                let seen = pixel(vm, x, y) & 0xff;
                // The right side is slanted by half a pixel.
                if x != 50 {
                    assert_eq!(seen, if inside { 64 } else { 0 }, "{n}: {x}, {y}");
                } else {
                    assert!(seen == 0 || seen == 64, "{n}: {x}, {y}");
                }
            }
        }
    }

    // What is nearer stays, in whichever order the triangles come, also where they cut each other.
    let all = |near: [f64; 3], colour| {
        ([at(0.0, 0.0, near[0]), at(128.0, 0.0, near[1]), at(0.0, 96.0, near[2])], colour)
    };
    let (one, two) = (all([0.1, 0.9, 0.1], 0xff), all([0.5, 0.5, 0.5], 0xff00));
    for order in [[one, two], [two, one]] {
        clear(vm, d);
        put(vm, &order);
        assert_eq!(draw(vm, d, &[command(2, DEPTH, 0, 255)]), Ok(()));
        // 0.1 + 0.8 * x / 128 is 0.5 at 64, beyond the picture, but a corner is lower.
        assert_eq!([pixel(vm, 0, 0), pixel(vm, 63, 0)], [0xff00_ff00; 2]);
        let held = vm.load(DEPTH, 4).unwrap();
        assert_eq!(held, 1 << 31);
    }
    let one = all([0.1, 1.0, 0.1], 0xff);
    for order in [[one, two], [two, one]] {
        clear(vm, d);
        put(vm, &order);
        assert_eq!(draw(vm, d, &[command(2, DEPTH, 0, 255)]), Ok(()));
        // 0.1 + 0.9 * x / 128 is 0.5 at 56.9.
        assert_eq!([pixel(vm, 56, 0), pixel(vm, 57, 0)], [0xff00_ff00, 0xff00_00ff]);
    }

    // A floor: at row y it is 1 / y away, and the texture is as far away as that.
    for y in 0..32 {
        for x in 0..32 {
            vm.store(TEXTURE + 4 * (32 * y + x), 4, 0xff00_0000 | y << 8 | x).unwrap();
        }
    }
    let ground = |x: f64, y: f64| {
        let near = y / 64.0;
        [x, y, near, (x - 32.03) / near, 100.03 / near, 1.0]
    };
    put(vm, &[
        ([ground(0.0, 8.0), ground(64.0, 8.0), ground(64.0, 48.0)], 0),
        ([ground(0.0, 8.0), ground(64.0, 48.0), ground(0.0, 48.0)], 0),
    ]);
    clear(vm, d);
    assert_eq!(draw(vm, d, &[command(2, DEPTH, TEXTURE, 255)]), Ok(()));
    for y in 8..HEIGHT {
        for x in 0..WIDTH {
            let near = (y as f64 + 0.5) / 64.0;
            let u = ((x as f64 + 0.5 - 32.03) / near).floor() as i64;
            let v = (100.03 / near).floor() as i64;
            let texel = 0xff00_0000 | (v.rem_euclid(32) as u32) << 8 | u.rem_euclid(32) as u32;
            assert_eq!(pixel(vm, x, y), texel, "{x}, {y}");
        }
    }
    assert_eq!(pixel(vm, 5, 7), 0);

    // Light, holes in a texture, and sides.
    let mut dim = all([0.5; 3], 0xc8_64_32);
    dim.0.iter_mut().for_each(|corner| corner[5] = 0.5);
    clear(vm, d);
    put(vm, &[dim]);
    let mut foggy = command(1, 0, 0, 255);
    foggy[13] = 0xff;
    assert_eq!(draw(vm, d, &[foggy]), Ok(()));
    // 128 parts of the colour and 127 of the fog
    assert_eq!(pixel(vm, 3, 3), 0xff64_3298);
    vm.store(TEXTURE, 4, 0x12_3456).unwrap();
    clear(vm, d);
    let mut flat = all([1.0; 3], 0);
    for (corner, [u, v]) in flat.0.iter_mut().zip([[0.0, 0.0], [128.0, 0.0], [0.0, 96.0]]) {
        [corner[3], corner[4]] = [u, v];
    }
    put(vm, &[flat]);
    assert_eq!(draw(vm, d, &[command(1, DEPTH, TEXTURE, 255)]), Ok(()));
    assert_eq!([pixel(vm, 0, 0), pixel(vm, 1, 0), pixel(vm, 32, 0)], [0, 0xff00_0001, 0]);
    assert_eq!(vm.load(DEPTH, 4), Ok(0));
    for (turned, sided, shows) in [(false, false, true), (false, true, true), (true, false, true), (true, true, false)] {
        clear(vm, d);
        let mut triangle = all([0.5; 3], 0xff | if sided { ONE_SIDED } else { 0 });
        if turned {
            triangle.0.swap(1, 2);
        }
        put(vm, &[triangle]);
        assert_eq!(draw(vm, d, &[command(1, 0, 0, 255)]), Ok(()));
        assert_eq!(pixel(vm, 0, 0) != 0, shows, "{turned} {sided}");
    }

    // Only a part, and the screen.
    clear(vm, d);
    let mut some = command(1, 0, 0, 255);
    [some[4], some[5], some[6], some[7]] = [2, -1, 1, 3];
    assert_eq!(draw(vm, d, &[some]), Ok(()));
    let here = [(1, 0), (2, 0), (3, 0), (2, 1), (2, 2)].map(|(x, y)| pixel(vm, x, y) != 0);
    put(vm, &[all([0.5; 3], 0xff)]);
    assert_eq!(here, [false; 5]); // it was the one that faces away
    assert_eq!(draw(vm, d, &[some]), Ok(()));
    let here = [(1, 0), (2, 0), (3, 0), (2, 1), (2, 2)].map(|(x, y)| pixel(vm, x, y) != 0);
    assert_eq!(here, [false, true, false, true, false]);
    let mut seen = command(1, 0, 0, 255);
    [seen[1], seen[2], seen[3]] = [0; 3];
    assert_eq!(draw(vm, d, &[seen]), Ok(()));
    assert_eq!(d.0, [0xff00_00ff; 12]);

    // Corners as far away as they may be: the sums still fit.
    let most = 16_777_216.0;
    for turned in [false, true] {
        clear(vm, d);
        let mut huge = ([at(-most, -most, 1.0), at(most, -most, 1.0), at(20.0, most, 1.0)], 0xff);
        if turned {
            huge.0.swap(0, 1);
        }
        put(vm, &[huge]);
        assert_eq!(draw(vm, d, &[command(1, DEPTH, 0, 255)]), Ok(()));
        assert!((0..WIDTH * HEIGHT).all(|n| pixel(vm, n % WIDTH, n / WIDTH) == 0xff00_00ff));
    }

    // What can't be done is not begun, even if only the last triangle is wrong.
    clear(vm, d);
    let good = all([0.5; 3], 0xff);
    for (n, bad) in [(0, f64::NAN), (1, 1e9), (2, 0.0), (2, 1.5), (3, f64::INFINITY), (4, -1e30), (5, 1.1), (5, -0.1)] {
        let mut triangle = good;
        triangle.0[2][n] = bad;
        put(vm, &[good, triangle]);
        assert_eq!(draw(vm, d, &[command(2, 0, 0, 255)]), Err([0, 3, 0]), "{n} {bad}");
    }
    put(vm, &[(good.0, 1 << 33)]);
    assert_eq!(draw(vm, d, &[command(1, 0, 0, 255)]), Err([0, 3, 0]));
    put(vm, &[good]);
    assert_eq!(draw(vm, d, &[command(1, 0x50000, 0, 255)]), Err([0x50000, 1, 0]));
    assert_eq!(draw(vm, d, &[command(1, 0, 0x60000, 255)]), Err([0x60000, 0, 0]));
    assert_eq!(draw(vm, d, &[command(1, 0, TO, 255)]), Err([0, 3, 0]));
    for count in [0, 4097] {
        assert_eq!(draw(vm, d, &[command(count, 0, 0, 255)]), Err([0, 3, 0]));
    }
    assert_eq!(pixel(vm, 0, 0), 0);
    assert_eq!(vm.ring, KERNEL_RING);
}

/// A host that gives the bytes of a block back in the other order, unless it is told to refuse.
struct Mirror;

impl Devices for Mirror {
    fn read(&mut self, _: u64) -> Option<u64> {
        None
    }
    fn write(&mut self, _: u64, _: u64) -> Option<()> {
        None
    }
    fn guest(&mut self, fields: &mut guest::Fields, data: &mut [u8; guest::DATA]) -> bool {
        data[..fields[guest::field::COUNT] as usize].reverse();
        fields[guest::field::VALUE] += 1;
        fields[guest::field::WHAT] != guest::what::END
    }
}

#[test]
fn blocks_about_guests_go_through_the_page_table() {
    use guest::{BLOCK, field, what};
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x5000, 0x20000, page::WRITE | page::USER);
    let mut vm = Vm::new(&mut memory, cache());
    vm.set_page_table(table);
    let set = |vm: &mut Vm, field: usize, value| vm.store(0x5000 + 8 * field as u64, 8, value).unwrap();
    let ask = |vm: &mut Vm, at, len| {
        let worked = vm.guest(at, len, &mut Mirror);
        (worked, vm.control[control::FAULT_ADDRESS], vm.control[control::FAULT_ACCESS])
    };
    let size = BLOCK as u64;
    set(&mut vm, field::WHAT, what::READ);
    set(&mut vm, field::BUFFER, 0x5000);
    set(&mut vm, field::COUNT, 0);
    set(&mut vm, field::VALUE, 6);
    assert!(ask(&mut vm, 0x5000, size).0);
    assert_eq!(vm.load(0x5000 + 8 * field::VALUE as u64, 8), Ok(7));
    assert_eq!(vm.ring, KERNEL_RING);
    // A buffer must have room for all that could come back, so this one would need a second page.
    set(&mut vm, field::BUFFER, 0x5800);
    let fault = Access::Write as u64;
    assert_eq!(ask(&mut vm, 0x5000, size), (false, 0x67ff, fault));
    assert_eq!(vm.load(0x5000 + 8 * field::VALUE as u64, 8), Ok(7)); // the host wasn't asked
    set(&mut vm, field::BUFFER, 0x5000);
    // A block of another size, too many bytes, and what the host refuses
    assert_eq!(ask(&mut vm, 0x5000, size - 8), (false, 0, 3));
    set(&mut vm, field::COUNT, guest::DATA as u64 + 1);
    assert_eq!(ask(&mut vm, 0x5000, size), (false, 0, 3));
    set(&mut vm, field::COUNT, 0);
    set(&mut vm, field::WHAT, what::END);
    assert_eq!(ask(&mut vm, 0x5000, size), (false, 0, 3));
    // The kernel's own memory is out of reach, although the kernel asks.
    assert!(!ask(&mut vm, KERNEL_BASE + 0x20000, size).0);
}

#[test]
fn bytes_that_belong_to_a_block_go_there_and_back() {
    use guest::{BLOCK, field};
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x5000, 0x20000, page::WRITE | page::USER);
    let mut vm = Vm::new(&mut memory, cache());
    vm.set_page_table(table);
    // The block is the buffer's end too: it is written last.
    vm.store(0x5000 + 8 * field::BUFFER as u64, 8, 0x5000).unwrap();
    vm.store(0x5000 + 8 * field::COUNT as u64, 8, 0x800).unwrap();
    vm.store(0x5400, 8, 0x0807_0605_0403_0201).unwrap();
    assert!(vm.guest(0x5000, BLOCK as u64, &mut Mirror));
    assert_eq!(vm.load(0x5000 + 0x800 - 0x400 - 8, 8), Ok(0x0102_0304_0506_0708));
}

#[test]
fn starter_goes_back_unless_told_that_it_works() {
    use starter::{PLACE_BLOCKS, PLACES, RESCUE, RESCUE_BLOCKS, STATE, State, ends_trial, job};
    let mut block = [0; BLOCK_SIZE];
    assert_eq!(State::read(&block), None);
    let mut state = State { machine: 0, place: 0, job: job::CHANGE, kernels: [5, 6], rescue: 7, undo: 0 };
    state.write(&mut block);
    assert_eq!(State::read(&block), Some(state));
    state.begin();
    assert_eq!((state.kernel(), state.rescue(), state.machine), ((PLACES[0], 5), Some(7), starter::MACHINE));
    // What the rescue program writes after its work
    (state.place, state.job) = (1, job::TRIAL);
    state.begin();
    assert_eq!((state.kernel(), state.rescue(), state.on_trial()), ((PLACES[1], 6), None, true));
    state.write(&mut block);
    assert!(!ends_trial(STATE, &block));
    let works = State { job: job::NONE, undo: 1, ..state };
    works.write(&mut block);
    assert!(ends_trial(STATE, &block) && !ends_trial(STATE + 1, &block));
    let mut later = works;
    later.begin();
    assert_eq!(later, works);
    // Nobody said so: the old one, until its files are back
    for _ in 0..2 {
        state.begin();
        assert_eq!((state.kernel(), state.rescue(), state.on_trial()), ((PLACES[0], 5), Some(7), false));
    }
    for (at, may) in [(0, false), (STATE - 1, false), (STATE, true), (PLACES[0], false), (PLACES[1] - 1, false),
                      (PLACES[1], true), (PLACES[1] + PLACE_BLOCKS - 1, true), (RESCUE, true)] {
        assert_eq!(state.may_write(at), may, "block {at}");
    }
    assert!(PLACES[1] == PLACES[0] + PLACE_BLOCKS && RESCUE == PLACES[1] + PLACE_BLOCKS && RESCUE + RESCUE_BLOCKS <= 4096);
    for wrong in [State { place: 2, ..works }, State { job: 5, ..works }, State { rescue: 1 << 40, ..works },
                  State { kernels: [1 << 40, 0], ..works }] {
        wrong.write(&mut block);
        assert_eq!(State::read(&block), None);
    }
}
