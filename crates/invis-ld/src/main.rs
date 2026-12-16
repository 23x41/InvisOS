//! InvisOS linker: joins object files into one image. Format: docs/ISA.md.

use invis_isa::{ALPHABET, DecodeError, GROUP_LENGTH, Kind, LABEL_DIGITS, Reader};
use invis_isa::{encode_container, encode_number, group_chars, load, parse_container};
use std::collections::{HashMap, HashSet};
use std::{env, fs, process::ExitCode};

/// Where an image starts running.
const ENTRY: &str = "start";
/// Groups in an address: its digits and the end marker.
const SLOT: usize = LABEL_DIGITS + 1;

struct Object {
    code: Vec<u8>,
    /// Labels other modules may use, and their addresses in this module.
    globals: Vec<(String, u64)>,
    /// Positions of addresses inside this module.
    local: Vec<usize>,
    /// Positions of addresses in other modules, and their labels.
    external: Vec<(usize, String)>,
}

fn string(reader: &mut Reader) -> Result<String, DecodeError> {
    let mut bytes = Vec::new();
    reader.string(|byte| bytes.push(byte))?;
    String::from_utf8(bytes).map_err(|_| DecodeError::Illegal)
}

fn parse_body(body: &[u8]) -> Result<Object, DecodeError> {
    let mut reader = Reader::new(body);
    let len = reader.number()?;
    let code = reader.take(len)?.to_vec();

    let position = |reader: &mut Reader| {
        let at = reader.number()?;
        let end = at.checked_add(SLOT as u64).ok_or(DecodeError::Illegal)?;
        if end <= len { Ok(at as usize) } else { Err(DecodeError::Illegal) }
    };
    let (mut globals, mut local, mut external) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..reader.number()? {
        let label = string(&mut reader)?;
        let address = reader.number()?;
        if address > len {
            return Err(DecodeError::Illegal);
        }
        globals.push((label, address));
    }
    for _ in 0..reader.number()? {
        local.push(position(&mut reader)?);
    }
    for _ in 0..reader.number()? {
        let at = position(&mut reader)?;
        external.push((at, string(&mut reader)?));
    }
    if reader.is_empty() {
        Ok(Object { code, globals, local, external })
    } else {
        Err(DecodeError::Illegal)
    }
}

fn parse(groups: &[u8]) -> Result<Object, String> {
    match parse_container(groups).map_err(|e| e.to_string())? {
        Some((Kind::Object, body)) => {
            parse_body(&groups[body]).map_err(|_| "bad object file".to_string())
        }
        Some((Kind::Image, _)) => Err("already linked".into()),
        None => Err("not an object file; its source needs a .global or .extern line".into()),
    }
}

/// Drops the objects from `library` on that nothing needs: they define neither the entry
/// point nor a label that a kept object uses.
fn keep_needed(objects: Vec<(String, Object)>, library: usize) -> Vec<(String, Object)> {
    let mut kept: Vec<bool> = (0..objects.len()).map(|i| i < library).collect();
    loop {
        let used: HashSet<&str> = (objects.iter().zip(&kept).filter(|(_, kept)| **kept))
            .flat_map(|((_, object), _)| object.external.iter().map(|(_, label)| label.as_str()))
            .chain([ENTRY])
            .collect();
        let needed = objects.iter().zip(&kept).position(|((_, object), kept)| {
            !kept && object.globals.iter().any(|(label, _)| used.contains(label.as_str()))
        });
        match needed {
            Some(i) => kept[i] = true,
            None => break,
        }
    }
    objects.into_iter().zip(kept).filter(|(_, kept)| *kept).map(|(object, _)| object).collect()
}

/// Links named objects, placed in the given order from address `origin`.
fn link(objects: &[(String, Object)], origin: u64) -> Result<Vec<u8>, String> {
    let mut code = Vec::new();
    let mut bases = Vec::new();
    let mut symbols: HashMap<&str, (u64, &str)> = HashMap::new();
    for (file, object) in objects {
        let base = origin + code.len() as u64;
        for (label, address) in &object.globals {
            if let Some((_, other)) = symbols.insert(label, (base + address, file)) {
                return Err(format!("{label} is defined in both {other} and {file}"));
            }
        }
        bases.push(base);
        code.extend(&object.code);
    }

    let mut missing = Vec::new();
    for ((file, object), base) in objects.iter().zip(bases) {
        let mut write = |at: usize, address: u64| {
            let mut slot = code[(base - origin) as usize + at..].iter_mut();
            encode_number(address, LABEL_DIGITS, |group| *slot.next().unwrap() = group);
        };
        for &at in &object.local {
            let address = Reader::new(&object.code[at..]).number().ok();
            let address = address.filter(|&a| a <= object.code.len() as u64);
            write(at, base + address.ok_or(format!("{file}: bad object file"))?);
        }
        for (at, label) in &object.external {
            match symbols.get(label.as_str()) {
                Some((address, _)) => write(*at, *address),
                None => missing.push(format!("{file}: {label} is not defined in any module")),
            }
        }
    }
    if !missing.is_empty() {
        missing.dedup();
        return Err(missing.join("\n"));
    }

    let (entry, file) = symbols.get(ENTRY).ok_or(format!("no module has a .global {ENTRY}"))?;
    if *entry - origin >= code.len() as u64 {
        return Err(format!("{file}: there is no code at {ENTRY}"));
    }
    if (origin + code.len() as u64) >> 48 != 0 {
        return Err("the image does not fit below address 2^48".into());
    }
    let mut body = Vec::new();
    encode_number(origin, 0, |group| body.push(group));
    encode_number(*entry, 0, |group| body.push(group));
    body.extend(code);
    let mut image = Vec::new();
    encode_container(Kind::Image, &body, |group| image.push(group));
    Ok(image)
}

const USAGE: &str = "usage: invis-ld [--base ADDRESS] MODULE.i... [--library MODULE.i...] -o IMAGE.i";

/// A decimal or 0x hex address, which may contain `_`.
fn address(text: &str) -> Option<u64> {
    let text = text.replace('_', "");
    let value = match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok()?,
        None => text.parse().ok()?,
    };
    (value >> 48 == 0).then_some(value)
}

fn run(args: &[String]) -> Result<(), String> {
    let (origin, args) = match args {
        [flag, base, rest @ ..] if flag == "--base" => {
            (address(base).ok_or(format!("bad base address: {base}"))?, rest)
        }
        _ => (0, args),
    };
    let [inputs @ .., flag, output] = args else {
        return Err(USAGE.into());
    };
    if flag != "-o" || inputs.is_empty() || inputs.contains(output) {
        return Err(USAGE.into());
    }
    let mut objects = Vec::new();
    let mut library = inputs.len();
    for path in inputs {
        if path == "--library" {
            library = objects.len();
            continue;
        }
        let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let mut groups = vec![0; text.len() / (GROUP_LENGTH * ALPHABET[0].len_utf8())];
        let len = load(&text, &mut groups).map_err(|e| format!("{path}: {e}"))?;
        let object = parse(&groups[..len]).map_err(|e| format!("{path}: {e}"))?;
        objects.push((path.clone(), object));
    }
    let objects = keep_needed(objects, library);
    let text: String = link(&objects, origin)?.into_iter().flat_map(group_chars).collect();
    fs::write(output, text).map_err(|e| format!("{output}: {e}"))
}

fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            for line in message.lines() {
                eprintln!("invis-ld: {line}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module holding one address, at position 0, followed by `pad` groups.
    fn module(name: &str, pad: usize, global: &str, external: Option<&str>) -> (String, Object) {
        let mut code = vec![0; LABEL_DIGITS];
        code.push(80);
        code.resize(SLOT + pad, 7);
        let object = Object {
            code,
            globals: vec![(global.into(), 1)],
            local: if external.is_none() { vec![0] } else { vec![] },
            external: external.iter().map(|label| (0, label.to_string())).collect(),
        };
        (name.into(), object)
    }

    fn read_address(code: &[u8]) -> u64 {
        Reader::new(code).number().unwrap()
    }

    #[test]
    fn addresses_are_moved_and_filled_in() {
        let modules = [module("a", 3, "start", Some("b")), module("b", 0, "b", None)];
        for origin in [0, 0x8000_0000_0000] {
            let image = link(&modules, origin).unwrap();
            let (kind, body) = parse_container(&image).unwrap().unwrap();
            assert_eq!(kind, Kind::Image);
            let mut reader = Reader::new(&image[body]);
            assert_eq!(reader.number(), Ok(origin));
            assert_eq!(reader.number(), Ok(origin + 1));
            let code = reader.take(27).unwrap();
            assert!(reader.is_empty());
            assert_eq!(read_address(code), origin + 16); // b: base 15, plus 1
            assert_eq!(read_address(&code[15..]), origin + 15); // address 0 of module b
        }
    }

    #[test]
    fn unused_library_modules_are_dropped() {
        let modules = vec![
            module("a", 0, "main", Some("c")),
            module("b", 0, "b", None),
            module("c", 0, "c", Some("d")),
            module("d", 0, "d", None),
            module("e", 0, "start", Some("main")),
        ];
        let kept: Vec<String> = keep_needed(modules, 1).into_iter().map(|(name, _)| name).collect();
        assert_eq!(kept, ["a", "c", "d", "e"]);
    }

    #[test]
    fn base_addresses_are_checked() {
        assert_eq!(address("0x8000_0000_0000"), Some(1 << 47));
        assert_eq!(address("65536"), Some(65536));
        assert_eq!(address("0x1_0000_0000_0000"), None);
        assert_eq!(address("x"), None);
    }

    #[test]
    fn mistakes_are_reported() {
        for (modules, error) in [
            (vec![module("a", 0, "x", None)], "no module has a .global start"),
            (
                vec![module("a", 0, "start", None), module("b", 0, "start", None)],
                "start is defined in both a and b",
            ),
            (
                vec![module("a", 0, "start", Some("gone"))],
                "a: gone is not defined in any module",
            ),
        ] {
            assert_eq!(link(&modules, 0), Err(error.to_string()));
        }
        assert!(parse(&[60]).is_err());
        assert!(parse_body(&[80, 80, 1, 80, 80, 80]).is_err()); // position outside the code
        assert!(parse_body(&[80, 80, 80, 80]).is_ok());
    }
}
