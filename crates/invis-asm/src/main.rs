//! InvisOS assembler: .iasm to .i, and back with -d. Syntax: docs/ISA.md.

use invis_isa::{ALPHABET, GROUP_LENGTH, Kind, LABEL_DIGITS, OPCODES, Opcode, Operand, Reader};
use invis_isa::{decode, encode_container, encode_number, encode_opcode, encode_string};
use invis_isa::{group_chars, load, parse_container};
use std::collections::{BTreeMap, HashMap};
use std::{env, fs, process::ExitCode};

const USAGE: &str = "usage: invis-asm PROGRAM.iasm -o PROGRAM.i
       invis-asm -d PROGRAM.i    (disassemble to standard output)";

/// How deeply .include may nest, which also stops a file including itself.
const MAX_INCLUDE_DEPTH: usize = 8;

/// A source line and where it came from, for messages: `file:line`, or just the
/// line number for text that is not from a file.
struct Line {
    place: String,
    text: String,
}

/// Reads a file into lines, replacing each `.include "FILE"` with that file's
/// lines. FILE is relative to the file that includes it.
fn read_source(path: &str, depth: usize) -> Result<Vec<Line>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let dir = std::path::Path::new(path).parent().unwrap_or(std::path::Path::new(""));
    let mut lines = Vec::new();
    for (i, text) in text.lines().enumerate() {
        let place = format!("{path}:{}", i + 1);
        let words = fields(text.trim()).map_err(|e| format!("{place}: {e}"))?;
        let Some(name) = words.first().and_then(|w| w.strip_prefix(".include ")) else {
            lines.push(Line { place, text: text.to_string() });
            continue;
        };
        if words.len() != 1 || depth >= MAX_INCLUDE_DEPTH {
            return Err(format!("{place}: bad or too deeply nested .include"));
        }
        let name = String::from_utf8(quoted(name.trim(), '"').map_err(|e| format!("{place}: {e}"))?)
            .map_err(|_| format!("{place}: bad file name"))?;
        let included = dir.join(name);
        lines.extend(read_source(&included.to_string_lossy(), depth + 1)?);
    }
    Ok(lines)
}

/// Splits a line into comma-separated fields, dropping the comment. Quotes protect
/// commas and semicolons.
fn fields(line: &str) -> Result<Vec<String>, String> {
    let (mut fields, mut field, mut quote) = (Vec::new(), String::new(), None);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ';') => break,
            (None, ',') => {
                fields.push(field.trim().to_string());
                field.clear();
                continue;
            }
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (Some(_), '\\') => {
                field.push(c);
                field.push(chars.next().ok_or("unfinished escape")?);
                continue;
            }
            _ => {}
        }
        field.push(c);
    }
    if quote.is_some() {
        return Err("missing closing quote".into());
    }
    if !field.trim().is_empty() || !fields.is_empty() {
        fields.push(field.trim().to_string());
    }
    Ok(fields)
}

/// The bytes of a quoted string or character.
fn quoted(text: &str, quote: char) -> Result<Vec<u8>, String> {
    let body = text
        .strip_prefix(quote)
        .and_then(|t| t.strip_suffix(quote))
        .ok_or(format!("expected {quote}...{quote}, found {text}"))?;
    let (mut bytes, mut chars) = (Vec::new(), body.chars());
    while let Some(c) = chars.next() {
        let c = match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some('0') => '\0',
                Some(c @ ('\\' | '"' | '\'')) => c,
                Some('x') => {
                    let hex: String = chars.by_ref().take(2).collect();
                    let valid = hex.len() == 2 && hex.chars().all(|c| c.is_ascii_hexdigit());
                    let byte = u8::from_str_radix(&hex, 16).ok().filter(|_| valid);
                    bytes.push(byte.ok_or("\\x needs two hex digits")?);
                    continue;
                }
                Some('u') => {
                    let bad = "bad \\u{...} escape";
                    let (code, rest) = chars.as_str().split_once('}').ok_or(bad)?;
                    chars = rest.chars();
                    code.strip_prefix('{')
                        .filter(|hex| !hex.starts_with('+'))
                        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                        .and_then(char::from_u32)
                        .ok_or(bad)?
                }
                _ => return Err("unknown escape".into()),
            },
            c if c == quote => return Err(format!("unexpected text after {quote}")),
            c => c,
        };
        bytes.extend(c.encode_utf8(&mut [0; 4]).bytes());
    }
    Ok(bytes)
}

/// A number written in the source: decimal, hex or a character.
fn number(text: &str) -> Result<u64, String> {
    let bad = || format!("bad number: {text}");
    if text.starts_with('\'') {
        return match quoted(text, '\'')?.as_slice() {
            [byte] => Ok((*byte).into()),
            _ => Err(bad()),
        };
    }
    let (negative, digits) = text.strip_prefix('-').map_or((false, text), |t| (true, t));
    let (hex, digits) = digits.strip_prefix("0x").map_or((false, digits), |t| (true, t));
    if !digits.starts_with(|c: char| c.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let radix = if hex { 16 } else { 10 };
    let value = u64::from_str_radix(&digits.replace('_', ""), radix).map_err(|_| bad())?;
    if !negative {
        Ok(value)
    } else if value <= 1 << 63 {
        Ok(value.wrapping_neg())
    } else {
        Err(bad())
    }
}

fn register(text: &str) -> Result<u8, String> {
    text.strip_prefix(['r', 'R'])
        .filter(|n| n.len() == 1 || !n.starts_with('0'))
        .and_then(|n| n.parse().ok())
        .filter(|&n| n < 32)
        .ok_or(format!("expected a register r0-r31, found {text}"))
}

fn is_label(text: &str) -> bool {
    !text.starts_with(|c: char| c.is_ascii_digit())
        && !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

#[derive(Default)]
struct Assembler {
    groups: Vec<u8>,
    labels: HashMap<String, usize>,
    /// Names given to numbers by .equ.
    constants: HashMap<String, u64>,
    /// Where an address must be filled in: position, label, place in the source.
    fixups: Vec<(usize, String, String)>,
    /// Labels that other modules may use, with the place that says so.
    globals: BTreeMap<String, String>,
    /// Labels defined in other modules, also with the place.
    externs: BTreeMap<String, String>,
}

impl Assembler {
    fn number(&mut self, value: u64, min_digits: usize) {
        encode_number(value, min_digits, |g| self.groups.push(g));
    }

    /// A number, or the name of one from .equ, which may have a minus sign.
    fn value(&self, text: &str) -> Result<u64, String> {
        if let Some(name) = text.strip_prefix('-').filter(|name| is_label(name)) {
            return self.value(name).map(u64::wrapping_neg);
        }
        match self.constants.get(text) {
            Some(&value) => Ok(value),
            None if is_label(text) => Err(format!("unknown constant {text}")),
            None => number(text),
        }
    }

    fn line(&mut self, line: &str, place: &str) -> Result<(), String> {
        if line.contains(ALPHABET) {
            return Err("invisible character in source; write it as \\u{200B}".into());
        }
        let mut rest = line.trim();
        if let Some((label, after)) = rest.split_once(':').filter(|(l, _)| is_label(l)) {
            if self.labels.insert(label.to_string(), self.groups.len()).is_some() {
                return Err(format!("label {label} is already defined"));
            }
            rest = after.trim();
        }
        let end = rest.find(|c: char| c.is_whitespace() || c == ';').unwrap_or(rest.len());
        let (name, args) = (&rest[..end], fields(&rest[end..])?);
        match (name, args.as_slice()) {
            ("", _) => {}
            (".string", [text]) => {
                let bytes = quoted(text, '"')?;
                encode_string(&bytes, |g| self.groups.push(g));
            }
            (".global" | ".extern", [_, ..]) => {
                for label in args {
                    if !is_label(&label) {
                        return Err(format!("bad label name: {label}"));
                    }
                    if self.globals.contains_key(&label) || self.externs.contains_key(&label) {
                        return Err(format!("label {label} is already .global or .extern"));
                    }
                    if name == ".global" {
                        self.globals.insert(label, place.to_string());
                    } else {
                        self.externs.insert(label, place.to_string());
                    }
                }
            }
            (".equ", [constant, value]) => {
                if !is_label(constant) {
                    return Err(format!("bad constant name: {constant}"));
                }
                let value = self.value(value)?;
                if self.constants.insert(constant.clone(), value).is_some() {
                    return Err(format!("constant {constant} is already defined"));
                }
            }
            (".include", _) => return Err(".include works only in files".into()),
            (".num", [value]) => self.number(self.value(value)?, 0),
            (".zero", [count]) => {
                let count = self.value(count)?;
                if count > 1 << 30 {
                    return Err(".zero is too large".into());
                }
                self.groups.resize(self.groups.len() + count as usize, 0);
            }
            (".group", [_, ..]) => {
                for arg in &args {
                    let group = self.value(arg)?;
                    if group > 80 {
                        return Err(format!("a group is 0-80, found {group}"));
                    }
                    self.groups.push(group as u8);
                }
            }
            _ if name.starts_with('.') => return Err(format!("bad directive: {rest}")),
            _ => self.instruction(name, &args, place)?,
        }
        Ok(())
    }

    fn instruction(&mut self, name: &str, args: &[String], place: &str) -> Result<(), String> {
        let op: &Opcode = OPCODES
            .iter()
            .find(|op| op.mnemonic.eq_ignore_ascii_case(name))
            .ok_or(format!("unknown instruction {name}"))?;
        if args.len() != op.operands.len() {
            let (want, got) = (op.operands.len(), args.len());
            return Err(format!("{} takes {want} operands, found {got}", op.mnemonic));
        }
        encode_opcode(op.code, |g| self.groups.push(g));
        for (kind, arg) in op.operands.iter().zip(args) {
            match kind {
                Operand::Reg => self.groups.push(register(arg)?),
                Operand::Num => self.number(self.value(arg)?, 0),
                Operand::Label if is_label(arg) && !self.constants.contains_key(arg) => {
                    self.fixups.push((self.groups.len(), arg.clone(), place.to_string()));
                    self.number(0, LABEL_DIGITS);
                }
                Operand::Label => {
                    let address = self.value(arg)?;
                    if address >= 1 << 48 {
                        return Err(format!("address is over 48 bits: {arg}"));
                    }
                    self.number(address, LABEL_DIGITS);
                }
            }
        }
        Ok(())
    }
}

/// Assembles text that is not from a file. Errors start with the line number.
fn assemble(source: &str) -> Result<Vec<u8>, String> {
    let lines = source.lines().enumerate();
    assemble_lines(&lines.map(|(i, text)| Line { place: (i + 1).to_string(), text: text.into() }).collect::<Vec<_>>())
}

/// Assembles lines to groups: an object if they use .global or .extern, otherwise a
/// plain program. Errors start with the place in the source.
fn assemble_lines(lines: &[Line]) -> Result<Vec<u8>, String> {
    let mut asm = Assembler::default();
    for line in lines {
        asm.line(&line.text, &line.place).map_err(|e| format!("{}: {e}", line.place))?;
    }
    if let Some((label, line)) = asm.externs.iter().find(|(l, _)| asm.labels.contains_key(*l)) {
        return Err(format!("{line}: label {label} is defined here, so it cannot be .extern"));
    }
    // Where the linker must adjust an address, and where it must fill one in.
    let (mut local, mut external) = (Vec::new(), Vec::new());
    for (at, label, line) in std::mem::take(&mut asm.fixups) {
        if asm.externs.contains_key(&label) {
            external.push((at, label));
            continue;
        }
        local.push(at);
        let address = asm.labels.get(&label).ok_or(format!("{line}: unknown label {label}"))?;
        let mut slot = asm.groups[at..].iter_mut();
        encode_number(*address as u64, LABEL_DIGITS, |g| *slot.next().unwrap() = g);
    }
    if asm.globals.is_empty() && asm.externs.is_empty() {
        return Ok(asm.groups);
    }

    let mut body = Vec::new();
    let mut put = |group| body.push(group);
    encode_number(asm.groups.len() as u64, 0, &mut put);
    asm.groups.iter().for_each(|&group| put(group));
    encode_number(asm.globals.len() as u64, 0, &mut put);
    for (label, line) in &asm.globals {
        let address = asm.labels.get(label).ok_or(format!("{line}: unknown label {label}"))?;
        encode_string(label.as_bytes(), &mut put);
        encode_number(*address as u64, 0, &mut put);
    }
    encode_number(local.len() as u64, 0, &mut put);
    for at in local {
        encode_number(at as u64, 0, &mut put);
    }
    encode_number(external.len() as u64, 0, &mut put);
    for (at, label) in external {
        encode_number(at as u64, 0, &mut put);
        encode_string(label.as_bytes(), &mut put);
    }
    let mut object = Vec::new();
    encode_container(Kind::Object, &body, |group| object.push(group));
    Ok(object)
}

/// Splits a file into what comes before its code, the code and what comes after.
fn split(groups: &[u8]) -> Result<(usize, usize), String> {
    let Some((kind, body)) = parse_container(groups).map_err(|e| e.to_string())? else {
        return Ok((0, groups.len()));
    };
    let mut reader = Reader::new(&groups[body.clone()]);
    // An image starts with its base and entry point, an object with its code length.
    let number = reader.number().map_err(|_| "bad header")?;
    if kind == Kind::Image {
        reader.number().map_err(|_| "bad header")?;
    }
    let start = body.start + reader.at;
    match kind {
        Kind::Image => Ok((start, groups.len())),
        Kind::Object => {
            reader.take(number).map_err(|_| "bad header")?;
            Ok((start, body.start + reader.at))
        }
    }
}

/// Disassembles a whole file. Headers and link tables become .group lines, so the
/// result assembles back to the same file.
fn disassemble_file(groups: &[u8]) -> Result<String, String> {
    let (start, end) = split(groups)?;
    let raw = |title: &str, groups: &[u8]| {
        let lines = groups.chunks(16).map(|chunk| {
            let list: Vec<String> = chunk.iter().map(u8::to_string).collect();
            format!("    .group {}\n", list.join(", "))
        });
        match groups {
            [] => String::new(),
            _ => format!("; {title}\n{}", lines.collect::<String>()),
        }
    };
    Ok(raw("header", &groups[..start])
        + &disassemble(&groups[start..end])
        + &raw("link tables", &groups[end..]))
}

/// Writes groups as assembly that assembles back to the same groups. Anything that
/// is not an instruction becomes .group, and data may look like instructions.
fn disassemble(groups: &[u8]) -> String {
    let (mut out, mut at) = (String::new(), 0);
    while at < groups.len() {
        let mut len = 1;
        let mut text = format!(".group {}", groups[at]);
        if let Ok(ins) = decode(&groups[at..]) {
            let line = ins.to_string();
            // Numbers with unusual padding would not survive the round trip.
            if assemble(&line).is_ok_and(|g| g == groups[at..at + ins.len]) {
                (len, text) = (ins.len, line);
            }
        }
        out += &format!("    {text:<40}; {at}\n");
        at += len;
    }
    out
}

fn run(args: &[&str]) -> Result<(), String> {
    let read = |path: &str| fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    match args {
        ["-d", input] => {
            let text = read(input)?;
            let mut groups = vec![0; text.len() / (GROUP_LENGTH * ALPHABET[0].len_utf8())];
            let len = load(&text, &mut groups).map_err(|e| format!("{input}: {e}"))?;
            print!("{}", disassemble_file(&groups[..len]).map_err(|e| format!("{input}: {e}"))?);
            Ok(())
        }
        [input, "-o", output] if input != output => {
            let groups = assemble_lines(&read_source(input, 0)?)?;
            let text: String = groups.into_iter().flat_map(group_chars).collect();
            fs::write(output, text).map_err(|e| format!("{output}: {e}"))
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("invis-asm: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_known_groups() {
        assert_eq!(assemble("MOV r1, r31 ; copy"), Ok(vec![1, 1, 31]));
        assert_eq!(assemble("LIT r0, 28"), Ok(vec![2, 0, 1, 1, 80]));
        assert_eq!(assemble("HALT r0"), Ok(vec![80, 50, 0]));
        assert_eq!(assemble(".string \"A;\\n\""), Ok(vec![3, 80, 2, 11, 2, 5, 0, 10]));
        let jump = [61, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 13, 80];
        assert_eq!(assemble("JMP end\nend:"), Ok(jump.to_vec()));
    }

    #[test]
    fn reports_mistakes_with_the_line() {
        for (source, error) in [
            ("\nBAD r1", "2: unknown instruction BAD"),
            ("MOV r1", "1: MOV takes 2 operands, found 1"),
            ("PUSH r32", "1: expected a register r0-r31, found r32"),
            (".string \"\\u{41\"", "1: bad \\u{...} escape"),
            (".string \"\\u{+41}\"", "1: bad \\u{...} escape"),
            ("JMP away", "1: unknown label away"),
            ("a:\na:", "2: label a is already defined"),
            ("LIT r1, 18446744073709551616", "1: bad number: 18446744073709551616"),
            (".string \"x", "1: missing closing quote"),
            (".group 81", "1: a group is 0-80, found 81"),
            (".global a", "1: unknown label a"),
            (".extern a\na:", "1: label a is defined here, so it cannot be .extern"),
            (".extern a\n.global a", "2: label a is already .global or .extern"),
            ("LIT r1, SIZE", "1: unknown constant SIZE"),
            (".equ A, 1\n.equ A, 2", "2: constant A is already defined"),
            (".include \"x\"", "1: .include works only in files"),
        ] {
            assert_eq!(assemble(source), Err(error.to_string()));
        }
        assert!(assemble(&format!("; {}", ALPHABET[0])).is_err());
    }

    #[test]
    fn constants_stand_for_numbers() {
        let named = assemble(".equ SIZE, 0x1c\n.equ SAME, SIZE\nLIT r0, SAME\nJMP SIZE\n.num SIZE");
        let plain = assemble("LIT r0, 28\nJMP 28\n.num 28");
        assert_eq!(named, plain);
        assert_eq!(assemble(".equ E, 4\nLIT r0, -E"), assemble("LIT r0, -4"));
    }

    #[test]
    fn modules_become_objects() {
        let source = ".global f\n.extern g\nNOP\nf: JMP f\nJMP g";
        let object = assemble(source).unwrap();
        let (kind, body) = parse_container(&object).unwrap().unwrap();
        assert_eq!(kind, Kind::Object);
        let tables = [1, 80, 1, 80, 3, 21, 1, 80, 1, 80, 2, 80, 1, 80, 15, 80, 1, 80, 3, 22];
        let (start, end) = split(&object).unwrap();
        assert_eq!(object[body.start..start], [1, 0, 80]);
        assert_eq!(object[start..start + 3], [60, 61, 0]);
        assert_eq!(object[end..], tables);
        assert_eq!(assemble(&disassemble_file(&object).unwrap()), Ok(object));
    }

    #[test]
    fn disassembly_round_trips_any_groups() {
        let mut seed = 1u32;
        for _ in 0..500 {
            let groups: Vec<u8> = (0..60)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 16) as u8 % 81
                })
                .collect();
            assert_eq!(assemble(&disassemble(&groups)), Ok(groups));
        }
    }
}
