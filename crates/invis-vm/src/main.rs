//! Runs a .i program or linked image on Linux, with the terminal as the console.
//! Further files are boot modules: their text is placed in memory for the kernel,
//! under the name before `=` if there is one.

use invis_vm::{
    BLOCK_SIZE, CONSOLE_IRQ, Devices, Event, MEMORY_SIZE, Module, Trap, Vm, cause, device,
};
use std::io::{self, BufWriter, IsTerminal, Read, Write};
use std::os::unix::fs::FileExt;
use std::process::{Command, ExitCode, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};

/// Exit status when the program traps.
const TRAPPED: u8 = 70;
/// Exit status when --stop-after-writes stops the machine.
const CUT_OFF: i32 = 75;

const USAGE: &str = "usage: invis-vm [--deterministic] [--trace FILE] [--disk IMAGE]...
                [--stop-after-writes N] PROGRAM.i [[NAME=]MODULE...]";

/// Typing this (Ctrl-]) at a terminal stops the VM, since Ctrl-C goes to InvisOS.
const STOP_KEY: u8 = 0x1d;

/// The terminal's settings before the VM changed them, to put back at the end.
static TERMINAL: OnceLock<String> = OnceLock::new();

/// Lets bytes through one at a time, without echo, and lets Ctrl-C through as a byte.
fn terminal_raw() {
    let stty = |args: &[&str]| {
        Command::new("stty").args(args).stdin(Stdio::inherit()).stderr(Stdio::null()).output()
    };
    if let Ok(saved) = stty(&["-g"]) {
        if saved.status.success() {
            let _ = TERMINAL.set(String::from_utf8_lossy(&saved.stdout).trim().to_string());
            let _ = stty(&["-icanon", "-echo", "-isig", "min", "1"]);
        }
    }
}

fn terminal_restore() {
    if let Some(saved) = TERMINAL.get() {
        let _ = Command::new("stty").arg(saved).stdin(Stdio::inherit()).status();
    }
}

/// Console input. A thread reads standard input so that the VM can ask whether a
/// byte is waiting without stopping. In deterministic mode input is offered a line
/// at a time, and only when the machine is idle with no timer set: as if typed
/// whenever the system has nothing left to do but wait for it. So a scripted
/// session runs the same way every time.
struct Console {
    bytes: Receiver<u8>,
    /// Some(Some(byte)) or Some(None) for the end of input, once seen.
    peeked: Option<Option<u8>>,
    /// The end of input has been read.
    ended: bool,
    deterministic: bool,
    /// Deterministic mode: whether input may be offered now.
    offering: bool,
}

impl Console {
    fn new(deterministic: bool) -> Self {
        let (send, bytes) = mpsc::channel();
        let interactive = io::stdin().is_terminal();
        thread::spawn(move || {
            for byte in io::stdin().lock().bytes() {
                match byte {
                    Ok(STOP_KEY) if interactive => {
                        terminal_restore();
                        eprintln!("\ninvis-vm: stopped with Ctrl-]");
                        std::process::exit(130);
                    }
                    Ok(byte) if send.send(byte).is_ok() => {}
                    _ => break,
                }
            }
        });
        Console { bytes, peeked: None, ended: false, deterministic, offering: false }
    }

    /// Looks at the next input without taking it, waiting for it if `wait`.
    fn peek(&mut self, wait: bool) -> Option<Option<u8>> {
        if self.peeked.is_none() && !self.ended {
            self.peeked = if wait {
                Some(self.bytes.recv().ok())
            } else {
                match self.bytes.try_recv() {
                    Ok(byte) => Some(Some(byte)),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => Some(None),
                }
            };
        }
        self.peeked
    }

    fn status(&mut self) -> u64 {
        if self.ended || (self.deterministic && !self.offering) {
            return device::NOTHING;
        }
        match self.peek(self.deterministic) {
            Some(Some(_)) => device::BYTE,
            Some(None) => device::END,
            None => device::NOTHING,
        }
    }

    fn read(&mut self) -> u64 {
        if self.ended {
            return u64::MAX;
        }
        let next = self.peek(true);
        self.peeked = None;
        match next.flatten() {
            Some(byte) => {
                // A line, Ctrl-C or Ctrl-D ends what is offered this time.
                if matches!(byte, b'\n' | b'\r' | 3 | 4) {
                    self.offering = false;
                }
                byte.into()
            }
            None => {
                self.ended = true;
                u64::MAX
            }
        }
    }
}

/// A disk image: a file of whole blocks.
struct Disk {
    file: fs::File,
    blocks: u64,
}

impl Disk {
    fn open(path: &str) -> Result<Self, String> {
        let file = fs::OpenOptions::new().read(true).write(true).open(path);
        let file = file.map_err(|e| format!("{path}: {e}"))?;
        let len = file.metadata().map_err(|e| format!("{path}: {e}"))?.len();
        if len == 0 || len % BLOCK_SIZE as u64 != 0 {
            return Err(format!("{path}: a disk image is a whole number of {BLOCK_SIZE}-byte blocks"));
        }
        Ok(Disk { file, blocks: len / BLOCK_SIZE as u64 })
    }
}

/// What the real-time clock says in deterministic mode: 2026-01-01, 00:00 UTC.
const FIXED_TIME: u64 = 1_767_225_600;

struct Host {
    disks: Vec<Disk>,
    /// Deterministic mode: the state of the random numbers.
    random: Option<u64>,
    /// Stop the machine after this many more disk writes, as if the power failed.
    writes_left: Option<u64>,
    console: Console,
    output: io::StdoutLock<'static>,
    started: Instant,
    trace: Option<BufWriter<fs::File>>,
}

/// A trap cause as words, for traces.
fn cause_name(cause: u64) -> String {
    let names = [
        "illegal instruction",
        "division by zero",
        "breakpoint",
        "memory fault",
        "privileged instruction",
        "device fault",
        "not implemented",
        "system call",
    ];
    match cause.checked_sub(cause::INTERRUPT) {
        Some(irq) => format!("interrupt {irq}"),
        None => names.get(cause as usize).map_or(format!("cause {cause}"), |n| n.to_string()),
    }
}

impl Host {
    fn real_time(&self) -> u64 {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(now) if self.random.is_none() => now.as_secs(),
            _ => FIXED_TIME,
        }
    }

    /// From the host's own source, or in deterministic mode the splitmix64 sequence.
    fn random(&mut self) -> Option<u64> {
        let Some(state) = &mut self.random else {
            let mut bytes = [0; 8];
            fs::File::open("/dev/urandom").ok()?.read_exact(&mut bytes).ok()?;
            return Some(u64::from_le_bytes(bytes));
        };
        *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = *state;
        mixed = (mixed ^ mixed >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        Some(mixed ^ mixed >> 31)
    }

    fn disk(&self, disk: u64, block: u64) -> Option<&Disk> {
        self.disks.get(disk as usize).filter(|d| block < d.blocks)
    }
}

impl Devices for Host {
    fn read_block(&mut self, disk: u64, block: u64, data: &mut [u8; BLOCK_SIZE]) -> Option<bool> {
        let disk = self.disk(disk, block)?;
        Some(disk.file.read_exact_at(data, block * BLOCK_SIZE as u64).is_ok())
    }

    fn write_block(&mut self, disk: u64, block: u64, data: &[u8; BLOCK_SIZE]) -> Option<bool> {
        let written = self.disk(disk, block)?.file.write_all_at(data, block * BLOCK_SIZE as u64);
        if let Some(left) = &mut self.writes_left {
            *left = left.saturating_sub(1);
            if *left == 0 {
                let _ = self.output.flush();
                terminal_restore();
                eprintln!("invis-vm: stopped by --stop-after-writes");
                std::process::exit(CUT_OFF);
            }
        }
        Some(written.is_ok())
    }

    fn read(&mut self, register: u64) -> Option<u64> {
        match register {
            device::CONSOLE => {
                self.output.flush().ok()?;
                Some(self.console.read())
            }
            device::CONSOLE_STATUS => Some(self.console.status()),
            device::REAL_TIME => Some(self.real_time()),
            device::RANDOM => self.random(),
            _ => {
                let disk = register.checked_sub(device::DISK_SIZE).filter(|&n| n < device::DISKS)?;
                Some(self.disks.get(disk as usize).map_or(0, |d| d.blocks))
            }
        }
    }

    fn write(&mut self, register: u64, value: u64) -> Option<()> {
        if register != device::CONSOLE {
            return None;
        }
        self.output.write_all(&[value as u8]).ok()
    }

    fn now(&mut self) -> u64 {
        self.started.elapsed().as_nanos() as u64
    }

    fn interrupts(&mut self) -> u64 {
        if self.console.status() == device::NOTHING { 0 } else { 1 << CONSOLE_IRQ }
    }

    fn idle(&mut self, until: Option<u64>) -> bool {
        let _ = self.output.flush();
        let console = &mut self.console;
        if console.deterministic {
            console.offering = until.is_none();
            return console.status() != device::NOTHING;
        }
        if console.status() != device::NOTHING {
            return true;
        }
        let wait = until.map(|at| Duration::from_nanos(at).saturating_sub(self.started.elapsed()));
        if console.ended {
            thread::sleep(wait.unwrap_or_default());
            return false;
        }
        let next = match wait {
            Some(wait) => console.bytes.recv_timeout(wait),
            None => console.bytes.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Ok(byte) => console.peeked = Some(Some(byte)),
            Err(RecvTimeoutError::Timeout) => return false,
            Err(RecvTimeoutError::Disconnected) => console.peeked = Some(None),
        }
        true
    }

    fn log(&mut self, message: &[u8]) {
        let _ = self.output.flush();
        eprintln!("invis-vm: log: {}", String::from_utf8_lossy(message));
    }

    fn event(&mut self, time: u64, event: Event) {
        let Some(trace) = &mut self.trace else { return };
        let _ = match event {
            Event::Enter { cause, pc } => writeln!(trace, "{time} enter {} pc {pc:#x}", cause_name(cause)),
            Event::Leave { pc, page_table } => {
                writeln!(trace, "{time} user pc {pc:#x} page table {page_table:#x}")
            }
        };
    }
}

/// The message of a PANIC, as the kernel sees memory.
fn panic_message(vm: &Vm, at: u64, len: u64) -> String {
    let bytes: Vec<u8> = (0..len.min(1024)).map_while(|i| vm.peek(at.wrapping_add(i))).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn run(args: &[String]) -> Result<u8, String> {
    let mut args = args.iter().map(String::as_str);
    let (mut deterministic, mut trace, mut files) = (false, None, Vec::new());
    let (mut disks, mut writes_left) = (Vec::new(), None);
    while let Some(arg) = args.next() {
        match arg {
            "--deterministic" => deterministic = true,
            "--trace" => {
                let path = args.next().ok_or(USAGE)?;
                let file = fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
                trace = Some(BufWriter::new(file));
            }
            "--disk" if disks.len() < device::DISKS as usize => {
                disks.push(Disk::open(args.next().ok_or(USAGE)?)?);
            }
            "--stop-after-writes" => {
                writes_left = Some(args.next().and_then(|n| n.parse().ok()).ok_or(USAGE)?);
            }
            _ if arg.starts_with('-') => return Err(USAGE.into()),
            _ => files.push(arg),
        }
    }
    let [path, module_paths @ ..] = files.as_slice() else {
        return Err(USAGE.into());
    };
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut texts = Vec::new();
    for module in module_paths {
        let (name, file) = module.split_once('=').unwrap_or(("", module));
        texts.push((name, fs::read(file).map_err(|e| format!("{file}: {e}"))?));
    }
    let modules: Vec<Module> =
        texts.iter().map(|(name, text)| Module { name: name.as_bytes(), text }).collect();

    let mut memory = vec![0; MEMORY_SIZE];
    let mut vm = Vm::new(&mut memory);
    vm.boot(&text, &modules).map_err(|e| format!("{path}: {e}"))?;
    vm.deterministic = deterministic;
    if io::stdin().is_terminal() {
        terminal_raw();
    }
    let mut host = Host {
        disks,
        random: deterministic.then_some(0),
        writes_left,
        console: Console::new(deterministic),
        output: io::stdout().lock(),
        started: Instant::now(),
        trace,
    };
    let mut result = vm.run(&mut host);
    while let Err(Trap::Reboot) = result {
        vm.boot(&text, &modules).map_err(|e| format!("{path}: {e}"))?;
        host.started = Instant::now();
        result = vm.run(&mut host);
    }
    terminal_restore();
    host.output.flush().map_err(|e| format!("console: {e}"))?;
    if let Some(trace) = &mut host.trace {
        trace.flush().map_err(|e| format!("trace: {e}"))?;
    }
    Ok(match result {
        // Keep a large status from wrapping round to 0, which means success.
        Ok(status) => status.min(255) as u8,
        Err(Trap::Panic(at, len)) => {
            eprintln!("invis-vm: panic at pc {}: {}", vm.pc, panic_message(&vm, at, len));
            TRAPPED
        }
        Err(trap) => {
            eprintln!("invis-vm: trap at pc {}: {trap}", vm.pc);
            TRAPPED
        }
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(status) => ExitCode::from(status),
        Err(message) => {
            eprintln!("invis-vm: {message}");
            ExitCode::from(2)
        }
    }
}
