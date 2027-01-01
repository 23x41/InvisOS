//! Runs a .i program or linked image on Linux, with the terminal as the console.
//! Further files are boot modules: their text is placed in memory for the kernel,
//! under the name before `=` if there is one. --boot starts what a PC's boot disk says, as invis-box does.

mod script;
mod sound;

use invis_vm::{
    BLOCK_SIZE, CONSOLE_IRQ, Cache, Devices, Event, FRAME_SIZE, MEMORY_SIZE, Module, NETWORK_IRQ,
    POINTER_IRQ, SOUND_BLOCK, SOUND_IRQ, Screen, Trap, Vm, cause, device, key, pointer,
    starter::{self, State},
};
use script::{Action, Script};
use sound::Sound;
use std::collections::VecDeque;
use std::io::{self, BufWriter, IsTerminal, Read, Write};
use std::os::unix::{fs::FileExt, net::{UnixListener, UnixStream}};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};

/// Exit status when the program traps.
const TRAPPED: u8 = 70;
/// Exit status when --stop-after-writes stops the machine.
const CUT_OFF: i32 = 75;

const USAGE: &str = "usage: invis-vm [--deterministic] [--trace FILE] [--disk IMAGE]...
                [--net SOCKET] [--stop-after-writes N]
                [--screen WIDTHxHEIGHT] [--script FILE] [--pictures DIRECTORY]
                [--sound FILE.wav]
                [--boot IMAGE | PROGRAM.i] [[NAME=]MODULE...]";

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

/// The terminal's rows times 65536, plus its columns, or 0 if there is none.
fn terminal_size() -> u64 {
    let size = Command::new("stty").arg("size").stdin(Stdio::inherit()).stderr(Stdio::null()).output();
    let text = size.map(|size| String::from_utf8_lossy(&size.stdout).into_owned()).unwrap_or_default();
    let mut numbers = text.split_whitespace().filter_map(|n| n.parse::<u16>().ok());
    match (numbers.next(), numbers.next()) {
        (Some(rows), Some(columns)) => u64::from(rows) << 16 | u64::from(columns),
        _ => 0,
    }
}

fn terminal_restore() {
    if let Some(saved) = TERMINAL.get() {
        let _ = Command::new("stty").arg(saved).stdin(Stdio::inherit()).status();
    }
}

/// What the threads that listen to the outside send to the VM.
enum Input {
    Byte(u8),
    End,
    Frame(Vec<u8>),
}

/// Console input. A thread reads standard input so that the VM can ask whether a
/// byte is waiting without stopping. In deterministic mode input is offered a line
/// at a time, and only when the machine is idle with no timer set: as if typed
/// whenever the system has nothing left to do but wait for it. So a scripted
/// session runs the same way every time.
struct Console {
    inputs: Receiver<Input>,
    /// Network frames that came while looking for a byte.
    frames: VecDeque<Vec<u8>>,
    /// Some(Some(byte)) or Some(None) for the end of input, once seen.
    peeked: Option<Option<u8>>,
    /// The end of input has been read.
    ended: bool,
    deterministic: bool,
    /// Deterministic mode: whether input may be offered now.
    offering: bool,
    /// Bytes that a script has typed. They come before all others.
    typed: VecDeque<u8>,
}

impl Console {
    fn new(deterministic: bool) -> (Self, Sender<Input>) {
        let (send, inputs) = mpsc::channel();
        let frames = send.clone();
        let interactive = io::stdin().is_terminal();
        thread::spawn(move || {
            for byte in io::stdin().lock().bytes() {
                match byte {
                    Ok(STOP_KEY) if interactive => {
                        terminal_restore();
                        eprintln!("\ninvis-vm: stopped with Ctrl-]");
                        std::process::exit(130);
                    }
                    Ok(byte) if send.send(Input::Byte(byte)).is_ok() => {}
                    _ => break,
                }
            }
            let _ = send.send(Input::End);
        });
        let (frames_waiting, peeked) = (VecDeque::new(), None);
        let console = Console {
            inputs,
            frames: frames_waiting,
            peeked,
            ended: false,
            deterministic,
            offering: false,
            typed: VecDeque::new(),
        };
        (console, frames)
    }

    fn take(&mut self, input: Input) {
        match input {
            Input::Byte(byte) => self.peeked = Some(Some(byte)),
            Input::End => self.peeked = Some(None),
            Input::Frame(frame) if self.frames.len() < FRAMES_WAITING => self.frames.push_back(frame),
            Input::Frame(_) => {} // lost: the kernel is too slow
        }
    }

    /// Looks at the next input without taking it, waiting for it if `wait`.
    fn peek(&mut self, wait: bool) -> Option<Option<u8>> {
        while self.peeked.is_none() && !self.ended {
            let input = if wait {
                self.inputs.recv().unwrap_or(Input::End)
            } else {
                match self.inputs.try_recv() {
                    Ok(input) => input,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => Input::End,
                }
            };
            self.take(input);
        }
        self.peeked
    }

    /// Takes in the frames that have arrived, also when there will be no more bytes.
    fn poll_frames(&mut self) -> bool {
        while self.ended || self.peeked.is_none() {
            let Ok(input) = self.inputs.try_recv() else { break };
            self.take(input);
        }
        !self.frames.is_empty()
    }

    fn status(&mut self) -> u64 {
        if !self.typed.is_empty() {
            return device::BYTE;
        }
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
        if let Some(byte) = self.typed.pop_front() {
            return byte.into();
        }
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

/// Frames that can wait for the kernel.
const FRAMES_WAITING: usize = 64;

/// A network cable: a Unix socket that carries each frame after its length, 4 bytes, most
/// significant first. QEMU and passt speak the same. The first to come waits at the socket,
/// the second connects to it; frames sent without anyone at the other end are lost.
struct Cable {
    address: u64,
    on: bool,
    other_end: Arc<Mutex<Option<UnixStream>>>,
}

impl Cable {
    fn connect(path: &str, address: u64, frames: Sender<Input>) -> Result<Self, String> {
        let other_end = Arc::new(Mutex::new(None));
        let shared = other_end.clone();
        // One VM at a time decides, or two that start together could both replace an old
        // socket and wait.
        let directory = Path::new(path).parent().filter(|p| !p.as_os_str().is_empty());
        let directory = fs::File::open(directory.unwrap_or(Path::new(".")));
        let _lock = directory.and_then(|d| d.lock().map(|()| d)).map_err(|e| format!("{path}: {e}"))?;
        let listen = match UnixStream::connect(path) {
            Ok(stream) => {
                plug(&shared, &stream);
                thread::spawn(move || receive_frames(stream, &frames));
                return Ok(Cable { address, on: false, other_end });
            }
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                fs::remove_file(path).and_then(|()| UnixListener::bind(path)) // left behind
            }
            Err(_) => UnixListener::bind(path),
        };
        let listener = listen.map_err(|e| format!("{path}: {e}"))?;
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                plug(&shared, &stream);
                receive_frames(stream, &frames);
            }
        });
        Ok(Cable { address, on: false, other_end })
    }

    fn send(&self, frame: &[u8]) {
        let mut other_end = self.other_end.lock().unwrap();
        let Some(stream) = other_end.as_mut() else { return };
        let message = [&(frame.len() as u32).to_be_bytes(), frame].concat();
        if stream.write_all(&message).is_err() {
            *other_end = None;
        }
    }
}

fn plug(other_end: &Mutex<Option<UnixStream>>, stream: &UnixStream) {
    *other_end.lock().unwrap() = stream.try_clone().ok();
}

/// Passes on frames until the other end goes away.
fn receive_frames(mut stream: UnixStream, frames: &Sender<Input>) {
    let mut len = [0; 4];
    while stream.read_exact(&mut len).is_ok() {
        let len = u32::from_be_bytes(len) as usize;
        if len > 65536 {
            break; // it isn't frames that come from there
        }
        let mut frame = vec![0; len];
        if stream.read_exact(&mut frame).is_err() {
            break;
        }
        // A card only takes whole frames, with at least their two addresses and type.
        if (14..=FRAME_SIZE).contains(&len) && frames.send(Input::Frame(frame)).is_err() {
            break;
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
        // Two machines on one disk would each undo what the other writes.
        file.try_lock().map_err(|_| format!("{path}: another machine is using this disk"))?;
        let len = file.metadata().map_err(|e| format!("{path}: {e}"))?.len();
        if len == 0 || len % BLOCK_SIZE as u64 != 0 {
            return Err(format!("{path}: a disk image is a whole number of {BLOCK_SIZE}-byte blocks"));
        }
        Ok(Disk { file, blocks: len / BLOCK_SIZE as u64 })
    }
}

/// The disk that a PC boots from, and what it said at the last start.
struct Boot {
    disk: Disk,
    state: State,
}

impl Boot {
    fn open(path: &str) -> Result<Self, String> {
        let state = State { machine: 0, place: 0, job: 0, kernels: [0; 2], rescue: 0, undo: 0 };
        let mut boot = Boot { disk: Disk::open(path)?, state };
        boot.choose().map_err(|e| format!("{path}: {e}"))?;
        Ok(boot)
    }

    /// Decides which kernel to start, and writes that down.
    fn choose(&mut self) -> Result<(), String> {
        let (mut block, at) = ([0; BLOCK_SIZE], starter::STATE * BLOCK_SIZE as u64);
        self.disk.file.read_exact_at(&mut block, at).map_err(|e| e.to_string())?;
        self.state = State::read(&block).ok_or("it doesn't say which kernel to start")?;
        self.state.begin();
        self.state.write(&mut block);
        self.disk.file.write_all_at(&block, at).map_err(|e| e.to_string())
    }

    /// Puts the kernel in the machine's memory, and the rescue program if it is its turn.
    fn start(&self, vm: &mut Vm) -> Result<(), String> {
        let read = |block: u64, len: usize| {
            let mut bytes = vec![0; len];
            self.disk.file.read_exact_at(&mut bytes, block * BLOCK_SIZE as u64).map_err(|e| e.to_string())?;
            Ok::<_, String>(bytes)
        };
        let (place, len) = self.state.kernel();
        let text = String::from_utf8(read(place, len)?).map_err(|_| "the kernel is damaged")?;
        let rescue = self.state.rescue().map(|len| read(starter::RESCUE, len)).transpose()?;
        let modules: Vec<Module> =
            rescue.iter().map(|text| Module { name: starter::RESCUE_NAME, text }).collect();
        vm.boot(&text, &modules).map_err(|e| format!("the kernel: {e}"))
    }
}

/// What the real-time clock says in deterministic mode: 2026-01-01, 00:00 UTC.
const FIXED_TIME: u64 = 1_767_225_600;

/// A screen that nobody sees, for tests: a script takes pictures of it.
struct Display {
    pixels: Vec<u32>,
    width: usize,
    height: usize,
    script: Script,
    pictures: String,
    buttons: u8,
    /// Whether the kernel wants to know which keys go down and up.
    keys: bool,
    /// What the pointer did that the kernel doesn't know yet.
    pointer: VecDeque<u64>,
}

impl Display {
    fn new(size: &str) -> Option<Self> {
        let (width, height) = size.split_once('x')?;
        let (width, height) = (width.parse().ok()?, height.parse().ok()?);
        let sizes = 1..=4096;
        (sizes.contains(&width) && sizes.contains(&height)).then(|| Display {
            pixels: vec![0; width * height],
            width,
            height,
            script: Script::new(),
            pictures: ".".into(),
            buttons: 0,
            keys: false,
            pointer: VecDeque::new(),
        })
    }

    /// Does what the script says until this time.
    fn act(&mut self, time: u64, console: &mut Console) {
        while self.script.front().is_some_and(|next| next.0 <= time) {
            let message = match self.script.pop_front().unwrap().1 {
                Action::Type(bytes) => {
                    console.typed.extend(bytes);
                    continue;
                }
                Action::Picture(name) => {
                    let path = format!("{}/{name}.ppm", self.pictures);
                    if let Err(e) = fs::write(&path, self.picture()) {
                        eprintln!("invis-vm: {path}: {e}");
                    }
                    continue;
                }
                Action::Move(x, y) => pointer(self.buttons, x, y, 0),
                Action::Button(button, down) => {
                    self.buttons = self.buttons & !(1 << button) | u8::from(down) << button;
                    pointer(self.buttons, 0, 0, 0)
                }
                Action::Key(..) if !self.keys => continue,
                Action::Key(number, down) => key(number, down),
                Action::Wheel(steps) => pointer(self.buttons, 0, 0, steps),
            };
            self.pointer.push_back(message);
        }
    }

    /// The screen as a PPM file.
    fn picture(&self) -> Vec<u8> {
        let mut file = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        file.extend(self.pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
        file
    }
}

struct Host {
    boot: Option<Boot>,
    display: Option<Display>,
    sound: Option<Sound>,
    /// Until when a new kernel must have said that it works
    trial: Option<u64>,
    /// The time when the VM last asked for interrupts.
    time: u64,
    disks: Vec<Disk>,
    /// Deterministic mode: the state of the random numbers.
    random: Option<u64>,
    /// Stop the machine after this many more disk writes, as if the power failed.
    writes_left: Option<u64>,
    console: Console,
    cable: Option<Cable>,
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

    /// The time now, or in deterministic mode when the VM last said it.
    fn moment(&self) -> u64 {
        if self.random.is_some() { self.time } else { self.started.elapsed().as_nanos() as u64 }
    }

    fn frames_wait(&mut self) -> bool {
        let Some(cable) = &self.cable else { return false };
        let some = self.console.poll_frames();
        if !cable.on {
            self.console.frames.clear();
        }
        some && cable.on
    }

    fn disk(&self, disk: u64, block: u64) -> Option<&Disk> {
        let boot = self.boot.as_ref().filter(|_| disk == starter::DISK).map(|boot| &boot.disk);
        boot.or(self.disks.get(disk as usize)).filter(|d| block < d.blocks)
    }
}

impl Devices for Host {
    fn read_block(&mut self, disk: u64, block: u64, data: &mut [u8; BLOCK_SIZE]) -> Option<bool> {
        let disk = self.disk(disk, block)?;
        Some(disk.file.read_exact_at(data, block * BLOCK_SIZE as u64).is_ok())
    }

    fn write_block(&mut self, disk: u64, block: u64, data: &[u8; BLOCK_SIZE]) -> Option<bool> {
        let to = self.disk(disk, block)?;
        if let Some(boot) = self.boot.as_ref().filter(|_| disk == starter::DISK) {
            if !boot.state.may_write(block) {
                return Some(false);
            }
        }
        let written = to.file.write_all_at(data, block * BLOCK_SIZE as u64);
        if disk == starter::DISK && starter::ends_trial(block, data) {
            self.trial = None;
        }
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
            device::CONSOLE_SIZE if self.random.is_none() => Some(terminal_size()),
            device::CONSOLE_SIZE => Some(0),
            device::SCREEN => {
                Some(self.display.as_ref().map_or(0, |d| (d.height << 16 | d.width) as u64))
            }
            device::POINTER => {
                Some(self.display.as_mut().and_then(|d| d.pointer.pop_front()).unwrap_or(0))
            }
            device::SOUND => {
                let time = self.moment();
                Some(self.sound.as_ref().map_or(0, |s| 1 + s.room(time) as u64))
            }
            device::GUESTS => Some(0), // only crates/invis-box can run them
            device::NET_ADDRESS => Some(self.cable.as_ref().map_or(0, |cable| cable.address)),
            device::NET_LENGTH => {
                self.frames_wait();
                Some(self.console.frames.front().map_or(0, |frame| frame.len() as u64))
            }
            _ => {
                let disk = register.checked_sub(device::DISK_SIZE).filter(|&n| n < device::DISKS)?;
                Some(self.disk(disk, 0).map_or(0, |d| d.blocks))
            }
        }
    }

    fn write(&mut self, register: u64, value: u64) -> Option<()> {
        match register {
            device::CONSOLE => self.output.write_all(&[value as u8]).ok(),
            device::NET_ADDRESS => {
                let cable = self.cable.as_mut()?;
                // Another address is no news: this card takes every frame.
                if value < 2 {
                    cable.on = value != 0;
                    self.console.frames.clear();
                }
                Some(())
            }
            device::SCREEN => self.display.as_mut().map(|d| {
                d.pixels.fill(0);
                d.keys = false;
            }),
            device::SOUND => self.sound.as_mut().map(|s| s.on = value != 0),
            device::POINTER => self.display.as_mut().map(|d| d.keys = value != 0),
            _ => None,
        }
    }

    fn now(&mut self) -> u64 {
        self.started.elapsed().as_nanos() as u64
    }

    fn interrupts(&mut self, time: u64) -> u64 {
        self.time = time;
        let mut moved = false;
        if let Some(display) = &mut self.display {
            display.act(time, &mut self.console);
            moved = !display.pointer.is_empty();
        }
        let typed = u64::from(self.console.status() != device::NOTHING) << CONSOLE_IRQ;
        let arrived = self.frames_wait();
        typed | u64::from(arrived) << NETWORK_IRQ | u64::from(moved) << POINTER_IRQ
            | u64::from(self.sound.as_ref().is_some_and(|s| s.wants(time))) << SOUND_IRQ
    }

    fn next_event(&mut self) -> Option<u64> {
        let action = self.display.as_ref().and_then(|d| d.script.front()).map(|next| next.0);
        let sound = self.sound.as_ref().and_then(Sound::next_event);
        action.into_iter().chain(sound).min()
    }

    fn screen(&mut self) -> Option<Screen<'_>> {
        let Display { pixels, width, height, .. } = self.display.as_mut()?;
        Some(Screen { pixels, width: *width, height: *height })
    }

    fn idle(&mut self, until: Option<u64>) -> bool {
        let _ = self.output.flush();
        let console = &mut self.console;
        if console.deterministic {
            console.offering = until.is_none();
            return console.status() != device::NOTHING;
        }
        let sound = self.sound.as_ref().and_then(Sound::next_event);
        if console.status() != device::NOTHING {
            return true;
        }
        loop {
            if console.peeked.is_some() && !console.ended || self.cable.as_ref().is_some_and(|c| c.on) && console.poll_frames() {
                return true;
            }
            let left = until.into_iter().chain(sound).min().map(|at| Duration::from_nanos(at).saturating_sub(self.started.elapsed()));
            if left == Some(Duration::ZERO) && sound.is_some_and(|at| until.is_none_or(|until| at < until)) {
                return true;
            }
            if left == Some(Duration::ZERO) || (left.is_none() && self.cable.is_none() && console.ended) {
                return false;
            }
            // Nothing can come any more if all senders are gone: then only time passes.
            match console.inputs.recv_timeout(left.unwrap_or(Duration::from_secs(3600))) {
                Ok(input) => console.take(input),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => thread::sleep(left.unwrap_or_default()),
            }
        }
    }

    fn play(&mut self, samples: &[u8; SOUND_BLOCK]) -> bool {
        let time = self.moment();
        self.sound.as_mut().is_some_and(|sound| sound.play(time, samples))
    }

    fn send_frame(&mut self, frame: &[u8]) -> bool {
        self.cable.as_ref().inspect(|cable| cable.send(frame)).is_some()
    }

    fn receive_frame(&mut self, frame: &mut [u8; FRAME_SIZE]) -> Option<usize> {
        let next = self.console.frames.pop_front()?;
        let len = next.len().min(FRAME_SIZE);
        frame[..len].copy_from_slice(&next[..len]);
        Some(len)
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

/// Runs until the end, or until a new kernel's time is up: then it gives None.
fn run_on_trial(vm: &mut Vm, host: &mut Host) -> Option<Result<u64, Trap>> {
    while let Some(end) = host.trial {
        match vm.step(host) {
            Ok(None) if host.time > end => return None,
            Ok(None) => {}
            Ok(Some(status)) => return Some(Ok(status)),
            Err(trap) => return Some(Err(trap)),
        }
    }
    Some(vm.run(host))
}

fn run(args: &[String]) -> Result<u8, String> {
    let mut args = args.iter().map(String::as_str);
    let (mut deterministic, mut trace, mut files) = (false, None, Vec::new());
    let (mut disks, mut writes_left, mut net) = (Vec::new(), None, None);
    let (mut display, mut script, mut pictures) = (None, None, None);
    let (mut sound, mut boot) = (None, None);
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
            "--boot" => boot = Some(Boot::open(args.next().ok_or(USAGE)?)?),
            "--net" => net = Some(args.next().ok_or(USAGE)?),
            "--screen" => display = Some(args.next().and_then(Display::new).ok_or(USAGE)?),
            "--sound" => {
                let path = args.next().ok_or(USAGE)?;
                sound = Some(Sound::new(path).map_err(|e| format!("{path}: {e}"))?);
            }
            "--script" => script = Some(args.next().ok_or(USAGE)?),
            "--pictures" => pictures = Some(args.next().ok_or(USAGE)?),
            "--stop-after-writes" => {
                writes_left = Some(args.next().and_then(|n| n.parse().ok()).ok_or(USAGE)?);
            }
            _ if arg.starts_with('-') => return Err(USAGE.into()),
            _ => files.push(arg),
        }
    }
    if deterministic && net.is_some() {
        return Err("a network is never deterministic: --net and --deterministic exclude each other".into());
    }
    if script.is_some() && !(deterministic && display.is_some()) {
        return Err("--script needs --deterministic and --screen".into());
    }
    if let Some(display) = &mut display {
        if let Some(path) = script {
            let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            display.script = script::read(&text).map_err(|e| format!("{path}: {e}"))?;
        }
        display.pictures = pictures.unwrap_or(".").into();
    }
    if boot.is_some() {
        if !files.is_empty() || disks.len() > starter::DISK as usize {
            return Err(USAGE.into());
        }
        files.push("");
    }
    let [path, module_paths @ ..] = files.as_slice() else {
        return Err(USAGE.into());
    };
    let mut text = String::new();
    if boot.is_none() {
        text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    }
    let mut texts = Vec::new();
    for module in module_paths {
        let (name, file) = module.split_once('=').unwrap_or(("", module));
        texts.push((name, fs::read(file).map_err(|e| format!("{file}: {e}"))?));
    }
    let modules: Vec<Module> =
        texts.iter().map(|(name, text)| Module { name: name.as_bytes(), text }).collect();

    let mut memory = vec![0; MEMORY_SIZE];
    // SAFETY: all zero bytes is a valid cache. It is too large for the stack.
    let mut cache = unsafe { Box::<Cache>::new_zeroed().assume_init() };
    let mut vm = Vm::new(&mut memory, &mut cache);
    if boot.is_none() {
        vm.boot(&text, &modules).map_err(|e| format!("{path}: {e}"))?;
    }
    vm.deterministic = deterministic;
    if io::stdin().is_terminal() {
        terminal_raw();
    }
    let (console, frames) = Console::new(deterministic);
    let mut host = Host {
        boot,
        trial: None,
        display,
        sound,
        time: 0,
        disks,
        random: deterministic.then_some(0),
        writes_left,
        console,
        cable: None,
        output: io::stdout().lock(),
        started: Instant::now(),
        trace,
    };
    if let Some(socket) = net {
        // A random address, marked as not given out by a manufacturer.
        let random = host.random().ok_or("no random numbers for the card's address")?;
        let address = random & 0xfcff_ffff_ffff | 0x0200_0000_0000;
        host.cable = Some(Cable::connect(socket, address, frames)?);
    }
    let mut first = true;
    let result = loop {
        // --boot with a new kernel: the old one comes back unless this one says that it works.
        let started = match &mut host.boot {
            Some(boot) => {
                if !first {
                    boot.choose().map_err(|e| format!("the boot disk: {e}"))?;
                }
                host.trial = boot.state.on_trial().then_some(starter::PATIENCE);
                boot.start(&mut vm)
            }
            None if first => Ok(()),
            None => vm.boot(&text, &modules).map_err(|e| format!("{path}: {e}")),
        };
        if !first {
            host.started = Instant::now();
            host.time = 0;
            if let Some(sound) = &mut host.sound {
                sound.restart();
            }
            if let Some(cable) = &mut host.cable {
                cable.on = false; // until the driver is there again
            }
            host.console.frames.clear();
        }
        first = false;
        let failed = match started {
            Err(why) if host.trial.is_none() => return Err(why),
            Err(why) => why,
            Ok(()) => match run_on_trial(&mut vm, &mut host) {
                Some(Err(Trap::Reboot)) => continue,
                Some(result) if host.trial.is_none() => break result,
                Some(result) => format!("it stopped: {result:?}"),
                None => "it took too long".into(),
            },
        };
        let _ = host.output.flush();
        eprintln!("invis-vm: the new InvisOS doesn't work, so the old one comes back: {failed}");
    };
    terminal_restore();
    host.output.flush().map_err(|e| format!("console: {e}"))?;
    if let Some(sound) = host.sound {
        sound.finish().map_err(|e| format!("sound: {e}"))?;
    }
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
