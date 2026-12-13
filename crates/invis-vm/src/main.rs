//! Runs an .invis program or linked image on Linux, with the terminal as the console.

use invis_vm::{Devices, Vm};
use std::io::{self, Read, Write};
use std::{env, fs, process::ExitCode};

const MEMORY: usize = 16 * 1024 * 1024;
/// Exit status when the program traps.
const TRAPPED: u8 = 70;

struct Host {
    input: io::StdinLock<'static>,
    output: io::StdoutLock<'static>,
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
}

fn run(path: &str) -> Result<u8, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut memory = vec![0; MEMORY];
    let entry = invis_isa::load_program(&text, &mut memory).map_err(|e| format!("{path}: {e}"))?;

    let mut host = Host { input: io::stdin().lock(), output: io::stdout().lock() };
    let mut vm = Vm::new(&mut memory);
    vm.pc = entry;
    let result = vm.run(&mut host);
    host.output.flush().map_err(|e| format!("console: {e}"))?;
    Ok(match result {
        // Keep a large status from wrapping round to 0, which means success.
        Ok(status) => status.min(255) as u8,
        Err(trap) => {
            eprintln!("invis-vm: trap at pc {}: {trap}", vm.pc);
            TRAPPED
        }
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("usage: invis-vm PROGRAM.invis");
        return ExitCode::from(2);
    };
    match run(path) {
        Ok(status) => ExitCode::from(status),
        Err(message) => {
            eprintln!("invis-vm: {message}");
            ExitCode::from(2)
        }
    }
}
