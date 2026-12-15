//! Runs a .i program or linked image on Linux, with the terminal as the console.
//! Further files are boot modules: their text is placed in memory for the kernel.

use invis_vm::{Devices, Event, MEMORY_SIZE, Trap, Vm, cause};
use std::io::{self, BufWriter, Read, Write};
use std::time::{Duration, Instant};
use std::{env, fs, process::ExitCode};

/// Exit status when the program traps.
const TRAPPED: u8 = 70;

const USAGE: &str = "usage: invis-vm [--deterministic] [--trace FILE] PROGRAM.i [MODULE...]";

struct Host {
    input: io::StdinLock<'static>,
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

impl Devices for Host {
    fn read(&mut self, register: u64) -> Option<u64> {
        if register != 0 {
            return None;
        }
        self.output.flush().ok()?;
        let mut byte = [0];
        Some(match self.input.read_exact(&mut byte) {
            Ok(()) => byte[0].into(),
            Err(_) => u64::MAX,
        })
    }

    fn write(&mut self, register: u64, value: u64) -> Option<()> {
        if register != 0 {
            return None;
        }
        self.output.write_all(&[value as u8]).ok()
    }

    fn now(&mut self) -> u64 {
        self.started.elapsed().as_nanos() as u64
    }

    fn sleep_until(&mut self, time: u64) {
        let _ = self.output.flush();
        if let Some(wait) = Duration::from_nanos(time).checked_sub(self.started.elapsed()) {
            std::thread::sleep(wait);
        }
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
    while let Some(arg) = args.next() {
        match arg {
            "--deterministic" => deterministic = true,
            "--trace" => {
                let path = args.next().ok_or(USAGE)?;
                let file = fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
                trace = Some(BufWriter::new(file));
            }
            _ if arg.starts_with('-') => return Err(USAGE.into()),
            _ => files.push(arg),
        }
    }
    let [path, module_paths @ ..] = files.as_slice() else {
        return Err(USAGE.into());
    };
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut modules = Vec::new();
    for module in module_paths {
        modules.push(fs::read(module).map_err(|e| format!("{module}: {e}"))?);
    }
    let modules: Vec<&[u8]> = modules.iter().map(Vec::as_slice).collect();

    let mut memory = vec![0; MEMORY_SIZE];
    let mut vm = Vm::new(&mut memory);
    vm.boot(&text, &modules).map_err(|e| format!("{path}: {e}"))?;
    vm.deterministic = deterministic;
    let mut host = Host {
        input: io::stdin().lock(),
        output: io::stdout().lock(),
        started: Instant::now(),
        trace,
    };
    let result = vm.run(&mut host);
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
