//! InvisOS assembler: .iasm to .invis, and back with -d. Syntax: docs/ISA.md.

use invis_isa::{ALPHABET, GROUP_LENGTH, LABEL_DIGITS, OPCODES, Opcode, Operand};
use invis_isa::{decode, encode_number, encode_opcode, group_chars, load};
use std::collections::HashMap;
use std::{env, fs, process::ExitCode};

const USAGE: &str = "usage: invis-asm PROGRAM.iasm -o PROGRAM.invis
       invis-asm -d PROGRAM.invis    (disassemble to standard output)";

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
                    let code: String = chars.by_ref().take_while(|&c| c != '}').collect();
                    code.strip_prefix('{')
                        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                        .and_then(char::from_u32)
                        .ok_or("bad \\u{...} escape")?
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
    /// Where an address must be filled in: position, label, line number.
    fixups: Vec<(usize, String, usize)>,
}

impl Assembler {
    fn number(&mut self, value: u64, min_digits: usize) {
        encode_number(value, min_digits, |g| self.groups.push(g));
    }

    fn line(&mut self, line: &str, line_number: usize) -> Result<(), String> {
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
                self.number(bytes.len() as u64, 0);
                self.groups.extend(bytes.iter().flat_map(|b| [b / 27, b % 27]));
            }
            (".num", [value]) => self.number(number(value)?, 0),
            (".zero", [count]) => {
                let count = number(count)?;
                if count > 1 << 30 {
                    return Err(".zero is too large".into());
                }
                self.groups.resize(self.groups.len() + count as usize, 0);
            }
            (".group", [_, ..]) => {
                for arg in &args {
                    let group = number(arg)?;
                    if group > 80 {
                        return Err(format!("a group is 0-80, found {group}"));
                    }
                    self.groups.push(group as u8);
                }
            }
            _ if name.starts_with('.') => return Err(format!("bad directive: {rest}")),
            _ => self.instruction(name, &args, line_number)?,
        }
        Ok(())
    }

    fn instruction(&mut self, name: &str, args: &[String], line: usize) -> Result<(), String> {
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
                Operand::Num => self.number(number(arg)?, 0),
                Operand::Label if is_label(arg) => {
                    self.fixups.push((self.groups.len(), arg.clone(), line));
                    self.number(0, LABEL_DIGITS);
                }
                Operand::Label => {
                    let address = number(arg)?;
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

/// Assembles a program to groups. Errors start with the line number.
fn assemble(source: &str) -> Result<Vec<u8>, String> {
    let mut asm = Assembler::default();
    for (i, line) in source.lines().enumerate() {
        asm.line(line, i + 1).map_err(|e| format!("{}: {e}", i + 1))?;
    }
    for (at, label, line) in std::mem::take(&mut asm.fixups) {
        let address = asm.labels.get(&label).ok_or(format!("{line}: unknown label {label}"))?;
        let mut slot = asm.groups[at..].iter_mut();
        encode_number(*address as u64, LABEL_DIGITS, |g| *slot.next().unwrap() = g);
    }
    Ok(asm.groups)
}

/// Writes groups as assembly that assembles back to the same groups. Anything that
/// is not an instruction becomes .group, and data may look like instructions.
fn disassemble(groups: &[u8]) -> String {
    let (mut out, mut at) = (String::new(), 0);
    while at < groups.len() {
        let mut len = 1;
        let mut text = format!(".group {}", groups[at]);
        if let Ok(ins) = decode(&groups[at..]) {
            let args: Vec<String> = (ins.opcode.operands.iter().zip(ins.args))
                .map(|(kind, arg)| match kind {
                    Operand::Reg => format!("r{arg}"),
                    _ => arg.to_string(),
                })
                .collect();
            let line = format!("{} {}", ins.opcode.mnemonic, args.join(", "));
            // Numbers with unusual padding would not survive the round trip.
            if assemble(&line).is_ok_and(|g| g == groups[at..at + ins.len]) {
                (len, text) = (ins.len, line.trim_end().to_string());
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
            let len = load(&text, &mut groups).map_err(|e| format!("{input}: {e:?}"))?;
            print!("{}", disassemble(&groups[..len]));
            Ok(())
        }
        [input, "-o", output] if input != output => {
            let groups = assemble(&read(input)?).map_err(|e| format!("{input}:{e}"))?;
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
            ("JMP away", "1: unknown label away"),
            ("a:\na:", "2: label a is already defined"),
            ("LIT r1, 18446744073709551616", "1: bad number: 18446744073709551616"),
            (".string \"x", "1: missing closing quote"),
            (".group 81", "1: a group is 0-80, found 81"),
        ] {
            assert_eq!(assemble(source), Err(error.to_string()));
        }
        assert!(assemble(&format!("; {}", ALPHABET[0])).is_err());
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
