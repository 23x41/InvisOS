//! InvisOS debugger. `--reveal` shows the invisible characters of any file.

use invis_isa::{ALPHABET, GROUP_LENGTH, LAST_GROUP, SYMBOLS};
use invis_vm::{CONSOLE_IRQ, Cache, Devices, KERNEL_RING, MEMORY_SIZE, Module, Trap, Vm, device};
use std::collections::BTreeSet;
use std::io::{self, BufRead, IsTerminal, Write};
use std::{env, fs, process::ExitCode};

const USAGE: &str = "usage: invis-dbg [--input FILE] PROGRAM.i [[NAME=]MODULE...]
       invis-dbg --reveal FILE";

const HELP: &str = "s [N]          step one instruction, or N
c              continue to a breakpoint, BREAK, trap or the end
b [ADDR]       set a breakpoint, or list them
d ADDR         delete a breakpoint
r              show registers and flags
m ADDR [N]     show N bytes of memory (default 64)
l [ADDR [N]]   list N instructions (default 10, from pc)
restart        start the program again, keeping breakpoints
q              quit
Breakpoints only work at the start of an instruction, as shown by l.
ADDR and N are decimal, 0x hex, pc, sp or a register such as r1.";

/// The program's console. Its output goes between the debugger's own lines.
struct Console<W> {
    out: W,
    input: Vec<u8>,
    read: usize,
    mid_line: bool,
}

impl<W> Console<W> {
    /// All the input is there from the start, then its end, then nothing.
    fn status(&self) -> u64 {
        match self.read.cmp(&self.input.len()) {
            std::cmp::Ordering::Less => device::BYTE,
            std::cmp::Ordering::Equal => device::END,
            std::cmp::Ordering::Greater => device::NOTHING,
        }
    }
}

impl<W: Write> Devices for Console<W> {
    fn read(&mut self, register: u64) -> Option<u64> {
        match register {
            device::CONSOLE => {
                let byte = self.input.get(self.read);
                self.read = (self.read + 1).min(self.input.len() + 1);
                Some(byte.map_or(u64::MAX, |&b| b.into()))
            }
            device::CONSOLE_STATUS => Some(self.status()),
            // The debugger has no disks, screen or guests, and always the same time and random number.
            device::REAL_TIME | device::RANDOM | device::CONSOLE_SIZE | device::SCREEN | device::POINTER
            | device::GUESTS => Some(0),
            device::DISK_SIZE.. if register < device::DISK_SIZE + device::DISKS => Some(0),
            _ => None,
        }
    }

    fn interrupts(&mut self, _time: u64) -> u64 {
        if self.status() == device::NOTHING { 0 } else { 1 << CONSOLE_IRQ }
    }

    fn idle(&mut self, _until: Option<u64>) -> bool {
        self.status() != device::NOTHING
    }

    fn write(&mut self, register: u64, value: u64) -> Option<()> {
        if register != device::CONSOLE {
            return None;
        }
        self.mid_line = value as u8 != b'\n';
        self.out.write_all(&[value as u8]).ok()
    }
}

impl<W: Write> Console<W> {
    /// Prints a line from the debugger.
    fn say(&mut self, text: &str) -> io::Result<()> {
        if std::mem::take(&mut self.mid_line) {
            writeln!(self.out)?;
        }
        writeln!(self.out, "{text}")
    }
}

/// A group as visible symbols, such as <v><.
fn symbols(group: u8) -> String {
    [27, 9, 3, 1].iter().map(|place| SYMBOLS[(group / place % 3) as usize]).collect()
}

struct Debugger<'a, W> {
    text: &'a str,
    modules: &'a [Module<'a>],
    vm: Vm<'a>,
    console: Console<W>,
    breakpoints: BTreeSet<u64>,
    /// Set when the program has halted.
    finished: bool,
}

impl<W: Write> Debugger<'_, W> {
    fn restart(&mut self) -> Result<(), String> {
        self.vm.boot(self.text, self.modules).map_err(|e| e.to_string())?;
        self.console.read = 0;
        self.finished = false;
        Ok(())
    }

    /// One line of a listing, and the address after it.
    fn describe(&self, at: u64) -> (String, u64) {
        let marker = if at == self.vm.pc { "=>" } else { "  " };
        let stop = if self.breakpoints.contains(&at) { '*' } else { ' ' };
        let Some(group) = self.vm.peek(at) else {
            return (format!("{marker}{stop}{at:>6}  (outside memory)"), at);
        };
        let (text, len) = match self.vm.instruction_at(at) {
            Some(ins) => (ins.to_string(), ins.len),
            None if group <= LAST_GROUP => (format!(".group {group}"), 1),
            None => (format!("byte {group}"), 1),
        };
        let groups: Vec<u8> = (at..at + len as u64).filter_map(|i| self.vm.peek(i)).collect();
        let shown: Vec<String> =
            groups.iter().filter(|&&g| g <= LAST_GROUP).map(|&g| symbols(g)).collect();
        let line = format!("{marker}{stop}{at:>6}  {text:<28}  {}", shown.join(" "));
        (line.trim_end().to_string(), at + len as u64)
    }

    /// Runs up to `limit` instructions, then shows why it stopped and what is next.
    fn run(&mut self, limit: u64) -> io::Result<()> {
        if self.finished {
            return self.console.say("the program has finished; use restart");
        }
        for _ in 0..limit {
            match self.vm.step(&mut self.console) {
                Ok(None) => {}
                Ok(Some(status)) => {
                    self.finished = true;
                    return self.console.say(&format!("finished with status {status}"));
                }
                Err(Trap::Breakpoint) => {
                    self.console.say(&format!("BREAK at {}", self.vm.pc))?;
                    // Move past it, so that the program can go on.
                    self.vm.pc = self.describe(self.vm.pc).1;
                    break;
                }
                Err(trap) => {
                    self.console.say(&format!("trap: {trap}"))?;
                    break;
                }
            }
            if self.breakpoints.contains(&self.vm.pc) {
                self.console.say(&format!("breakpoint at {}", self.vm.pc))?;
                break;
            }
        }
        let next = self.describe(self.vm.pc).0;
        self.console.say(&next)
    }

    fn registers(&mut self) -> io::Result<()> {
        for row in 0..8 {
            let cells = (0..4).map(|column| {
                let n = row + column * 8;
                format!("{:>3} {:016x}", format!("r{n}"), self.vm.registers[n])
            });
            let line = cells.collect::<Vec<_>>().join("  ");
            self.console.say(&line)?;
        }
        let flags: Vec<&str> = ["zero", "carry", "sign", "overflow"]
            .into_iter()
            .enumerate()
            .filter_map(|(bit, name)| (self.vm.flags >> bit & 1 == 1).then_some(name))
            .collect();
        let flags = if flags.is_empty() { "none".into() } else { flags.join(" ") };
        let mode = if self.vm.ring == KERNEL_RING { "kernel" } else { "user" };
        let (pc, sp) = (self.vm.pc, self.vm.sp);
        self.console.say(&format!("pc {pc}  sp {sp}  flags {flags}  {mode} mode"))
    }

    /// Shows memory as the kernel sees it now, up to the first address it can't read.
    fn memory(&mut self, at: u64, len: u64) -> io::Result<()> {
        let bytes: Vec<u8> =
            (0..len).map_while(|i| at.checked_add(i).and_then(|a| self.vm.peek(a))).collect();
        if bytes.is_empty() {
            return self.console.say("outside memory");
        }
        for (row, start) in bytes.chunks(16).zip((at..).step_by(16)) {
            let row: Vec<String> = row.iter().map(|b| format!("{b:02x}")).collect();
            self.console.say(&format!("{start:>8}  {}", row.join(" ")))?;
        }
        Ok(())
    }

    fn list(&mut self, mut at: u64, count: u64) -> io::Result<()> {
        for _ in 0..count {
            let (line, next) = self.describe(at);
            self.console.say(&line)?;
            if next == at {
                break;
            }
            at = next;
        }
        Ok(())
    }

    fn value(&self, text: &str) -> Option<u64> {
        match text {
            "pc" => Some(self.vm.pc),
            "sp" => Some(self.vm.sp),
            _ => {
                if let Some(n) = text.strip_prefix('r') {
                    return self.vm.registers.get(n.parse::<usize>().ok()?).copied();
                }
                match text.strip_prefix("0x") {
                    Some(hex) => u64::from_str_radix(hex, 16).ok(),
                    None => text.parse().ok(),
                }
            }
        }
    }

    /// Runs one command. Returns false to quit.
    fn command(&mut self, line: &str) -> io::Result<bool> {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else {
            return Ok(true);
        };
        let Some(args) = words.map(|w| self.value(w)).collect::<Option<Vec<u64>>>() else {
            self.console.say("bad address or number; h for help")?;
            return Ok(true);
        };
        match (name, args.as_slice()) {
            ("s", []) => self.run(1)?,
            ("s", &[count]) => self.run(count)?,
            ("c", []) => self.run(u64::MAX)?,
            ("b", &[at]) => {
                self.breakpoints.insert(at);
                let line = self.describe(at).0;
                self.console.say(&line)?;
                if self.vm.instruction_at(at).is_none() {
                    self.console.say("warning: no instruction there; use an address from l")?;
                }
            }
            ("b", []) => {
                for at in self.breakpoints.clone() {
                    let line = self.describe(at).0;
                    self.console.say(&line)?;
                }
            }
            ("d", &[at]) => {
                if !self.breakpoints.remove(&at) {
                    self.console.say("no breakpoint there")?;
                }
            }
            ("r", []) => self.registers()?,
            ("m", &[at]) => self.memory(at, 64)?,
            ("m", &[at, len]) => self.memory(at, len)?,
            ("l", []) => self.list(self.vm.pc, 10)?,
            ("l", &[at]) => self.list(at, 10)?,
            ("l", &[at, count]) => self.list(at, count)?,
            ("restart", []) => {
                // The same text already loaded once.
                self.restart().map_err(io::Error::other)?;
                let next = self.describe(self.vm.pc).0;
                self.console.say(&next)?;
            }
            ("q", []) => return Ok(false),
            ("h", _) => self.console.say(HELP)?,
            _ => self.console.say("unknown command; h for help")?,
        }
        Ok(true)
    }
}

fn debug(path: &str, modules: &[Module], input: Vec<u8>) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut memory = vec![0; MEMORY_SIZE];
    let console = Console { out: io::stdout().lock(), input, read: 0, mid_line: false };
    // SAFETY: all zero bytes is a valid cache. It is too large for the stack.
    let mut cache = unsafe { Box::<Cache>::new_zeroed().assume_init() };
    let mut debugger = Debugger {
        text: &text,
        modules,
        vm: Vm::new(&mut memory, &mut cache),
        console,
        breakpoints: BTreeSet::new(),
        finished: false,
    };
    debugger.restart().map_err(|e| format!("{path}: {e}"))?;

    let mut session = || -> io::Result<()> {
        let interactive = io::stdin().is_terminal();
        if interactive {
            debugger.console.say("h for help, q to quit")?;
        }
        debugger.list(debugger.vm.pc, 1)?;
        let mut commands = io::stdin().lock();
        loop {
            if interactive {
                write!(debugger.console.out, "(dbg) ")?;
            }
            debugger.console.out.flush()?;
            let mut line = String::new();
            if commands.read_line(&mut line)? == 0 || !debugger.command(&line)? {
                return debugger.console.out.flush();
            }
        }
    };
    session().map_err(|e| e.to_string())
}

/// One line per group: position, number, symbols and escapes. Characters that are
/// not part of the language get a line of their own.
fn reveal(text: &str) -> String {
    let (mut out, mut group, mut position) = (String::new(), Vec::new(), 0);
    let escapes = |group: &[char]| -> String {
        group.iter().map(|c| c.escape_unicode().to_string()).collect()
    };
    for (byte, c) in text.char_indices() {
        let Some(digit) = ALPHABET.iter().position(|&a| a == c) else {
            out += &format!("ignored: {} at byte {byte}\n", c.escape_unicode());
            continue;
        };
        group.push((c, digit as u8));
        if group.len() == GROUP_LENGTH {
            let value = group.iter().fold(0, |value, (_, digit)| value * 3 + digit);
            let chars: Vec<char> = group.drain(..).map(|(c, _)| c).collect();
            out += &format!("{position:>6}  {value:>2}  {}  {}\n", symbols(value), escapes(&chars));
            position += 1;
        }
    }
    if !group.is_empty() {
        let chars: Vec<char> = group.iter().map(|&(c, _)| c).collect();
        out += &format!("incomplete group: {}\n", escapes(&chars));
    }
    out
}

/// Reads the modules and debugs the program.
fn start(path: &str, modules: &[&str], input: Vec<u8>) -> Result<(), String> {
    let mut texts = Vec::new();
    for module in modules {
        let (name, file) = module.split_once('=').unwrap_or(("", module));
        texts.push((name, fs::read(file).map_err(|e| format!("{file}: {e}"))?));
    }
    let modules: Vec<Module> =
        texts.iter().map(|(name, text)| Module { name: name.as_bytes(), text }).collect();
    debug(path, &modules, input)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["--reveal", path] => fs::read_to_string(path)
            .and_then(|text| io::stdout().write_all(reveal(&text).as_bytes()))
            .map_err(|e| format!("{path}: {e}")),
        ["--input", input, path, modules @ ..] if !path.starts_with('-') => {
            fs::read(input).map_err(|e| format!("{input}: {e}")).and_then(|i| start(path, modules, i))
        }
        [path, modules @ ..] if !path.starts_with('-') => start(path, modules, Vec::new()),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("invis-dbg: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_shows_groups_and_strays() {
        let text = format!("{0}{0}{1}\u{feff}{2}{1}", ALPHABET[0], ALPHABET[1], ALPHABET[2]);
        let expected = "ignored: \\u{feff} at byte 9\n\
            \x20    0   5  <<v>  \\u{200b}\\u{200b}\\u{200c}\\u{200d}\n\
            incomplete group: \\u{200c}\n";
        assert_eq!(reveal(&text), expected);
    }
}
