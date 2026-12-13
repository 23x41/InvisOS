//! Turns opcodes.yaml into Rust. It reads only the one-line `{ key: value }` form
//! used in that file, and fails the build on anything else.

use std::{env, fmt::Write, fs, path::Path};

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let start = line.find(&format!("{key}: ")).unwrap_or_else(|| panic!("no {key}: {line}"));
    let rest = &line[start + key.len() + 2..];
    if let Some(list) = rest.strip_prefix('[') {
        &list[..list.find(']').expect("unclosed list")]
    } else if let Some(text) = rest.strip_prefix('"') {
        &text[..text.find('"').expect("unclosed string")]
    } else {
        rest[..rest.find([',', '}']).expect("unclosed entry")].trim()
    }
}

fn main() {
    let path = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../opcodes.yaml");
    println!("cargo::rerun-if-changed={}", path.display());
    let yaml = fs::read_to_string(&path).expect("read opcodes.yaml");

    let (mut section, mut alphabet, mut symbols, mut table, mut names) =
        (String::new(), String::new(), String::new(), String::new(), String::new());
    for line in yaml.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            section = line.split(':').next().unwrap().to_string();
            continue;
        }
        assert!(line.starts_with("  - { ") && line.ends_with(" }"), "unsupported form: {line}");
        match section.as_str() {
            "alphabet" => {
                let hex = field(line, "codepoint").trim_start_matches("0x");
                write!(alphabet, "'\\u{{{hex}}}', ").unwrap();
                write!(symbols, "'{}', ", field(line, "symbol")).unwrap();
            }
            "opcodes" => {
                let (code, name) = (field(line, "code"), field(line, "mnemonic"));
                let operands: String = field(line, "operands")
                    .split(',')
                    .map(str::trim)
                    .filter(|kind| !kind.is_empty())
                    .map(|kind| match kind {
                        "reg" => "Operand::Reg, ",
                        "num" => "Operand::Num, ",
                        "label" => "Operand::Label, ",
                        _ => panic!("unknown operand kind {kind}"),
                    })
                    .collect();
                let privileged = field(line, "privileged");
                writeln!(
                    table,
                    "Opcode {{ code: {code}, mnemonic: \"{name}\", operands: &[{operands}], privileged: {privileged} }},"
                )
                .unwrap();
                writeln!(names, "pub const {name}: u8 = {code};").unwrap();
            }
            _ => {}
        }
    }
    let out = format!(
        "/// The three characters, in digit order.\npub const ALPHABET: [char; 3] = [{alphabet}];\n\
         /// How each character is written in visible text, in digit order.\npub const SYMBOLS: [char; 3] = [{symbols}];\n\
         /// Every assigned opcode.\npub static OPCODES: &[Opcode] = &[\n{table}];\n\
         /// Opcode numbers by name.\npub mod op {{\n{names}}}\n"
    );
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("opcodes.rs"), out).unwrap();
}
