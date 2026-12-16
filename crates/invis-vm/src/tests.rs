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
    fn interrupts(&mut self) -> u64 {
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
    let mut vm = Vm::new(&mut memory);
    vm.pc = K; // the same code, through the window
    assert_eq!(vm.run(&mut Host::default()), Ok(0));
    assert_eq!(get(&memory, 0x30008), 0x1234);
}

#[test]
fn addresses_with_high_bits_fault() {
    let mut memory = vec![0; 0x1000];
    let vm = Vm::new(&mut memory);
    assert_eq!(vm.load(1 << 48, 1), Err(Trap::MemoryFault(1 << 48, Access::Read)));
    assert_eq!(vm.load(K + 0x1000, 1), Err(Trap::MemoryFault(K + 0x1000, Access::Read)));
    assert_eq!(vm.load(K + 0xffc, 8), Err(Trap::MemoryFault(K + 0x1000, Access::Read)));
}

#[test]
fn page_tables_translate_and_protect() {
    let mut memory = vec![0; 0x40000];
    let table = map(&mut memory, 0x7000_0000_0000, 0x30000, page::USER | page::WRITE);
    map(&mut memory, 0x5000, 0x31000, page::USER);
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
    vm.pc = K;
    assert_eq!(vm.run(&mut Host::default()), Ok(cause::MEMORY));
    assert_eq!(vm.control[control::FAULT_ADDRESS], 0x9003);
    assert_eq!(vm.control[control::FAULT_ACCESS], Access::Write as u64);
}

#[test]
fn syscall_saves_the_next_instruction() {
    let user = program(&[ins(op::LIT, &[9, 77]), ins(op::SYSCALL, &[])]);
    let (mut memory, block) = user_machine(&user, &[]);
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
    assert_eq!(vm.run(&mut Host::default()), Ok(0));
    assert_eq!((vm.registers[1], vm.flags & ZERO), (3, ZERO));
    assert_eq!(memory[0x1800..0x1803], [5, 80, 0]);
}

#[test]
fn wait_irq_without_a_timer_stops() {
    let mut memory = vec![0; 0x100];
    let code = ins(op::WAIT_IRQ, &[]);
    memory[..code.len()].copy_from_slice(&code);
    let mut vm = Vm::new(&mut memory);
    assert_eq!(vm.run(&mut Host::default()), Err(Trap::Deadlock));
}

#[test]
fn boot_lists_modules() {
    let mut memory = vec![0; 0x10000];
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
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
    let mut vm = Vm::new(&mut memory);
    let mut card = Card(vec![vec![1, 2, 3, 4, 5]], vec![]);
    vm.run(&mut card).unwrap();
    assert_eq!(card.1, [1, 2, 3, 4, 0]);
    let zero = |flags: u64| flags & 1;
    assert_eq!([10, 11, 12, 13].map(|r| zero(vm.registers[r])), [1, 1, 0, 0]);
}
