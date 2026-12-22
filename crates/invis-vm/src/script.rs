//! What a test does at the keyboard and the pointer, at fixed times, and the pictures that it
//! takes of the screen. A script has one thing on a line:
//!
//! | Line | Meaning |
//! | --- | --- |
//! | `wait N` | What follows comes N milliseconds later |
//! | `type TEXT` | Bytes for the console; `\n`, `\e`, `\\` and `\xNN` as elsewhere |
//! | `move X Y` | The pointer goes so far right and down |
//! | `hold KEY`, `let KEY` | A key goes down or up; KEY is its number (docs/ISA.md). It types nothing |
//! | `press N`, `release N` | A button: 1 left, 2 right, 3 middle |
//! | `wheel N` | The wheel, down if N is above 0 |
//! | `picture NAME` | The screen goes into NAME.ppm |
//! | `# ...` | Nothing |

use std::collections::VecDeque;

pub enum Action {
    Type(Vec<u8>),
    Move(i16, i16),
    Button(u8, bool),
    Wheel(i8),
    Key(u8, bool),
    Picture(String),
}

/// The actions with their times in nanoseconds.
pub type Script = VecDeque<(u64, Action)>;

fn text(source: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut rest = source.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'\\' => match rest.next()? {
                b'n' => b'\n',
                b'e' => 0x1b,
                b'\\' => b'\\',
                b'x' => {
                    let digits = [rest.next()?, rest.next()?];
                    u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?
                }
                _ => return None,
            },
            _ => byte,
        });
    }
    Some(bytes)
}

fn action(line: &str) -> Option<Action> {
    let (word, rest) = line.split_once(' ')?;
    let button = || rest.parse().ok().filter(|n| (1..=3).contains(n)).map(|n: u8| n - 1);
    Some(match word {
        "type" => Action::Type(text(rest)?),
        "move" => {
            let (x, y) = rest.split_once(' ')?;
            Action::Move(x.parse().ok()?, y.parse().ok()?)
        }
        "hold" => Action::Key(rest.parse().ok()?, true),
        "let" => Action::Key(rest.parse().ok()?, false),
        "press" => Action::Button(button()?, true),
        "release" => Action::Button(button()?, false),
        "wheel" => Action::Wheel(rest.parse().ok()?),
        "picture" if !rest.contains(['/', '.']) => Action::Picture(rest.into()),
        _ => return None,
    })
}

pub fn read(source: &str) -> Result<Script, String> {
    let mut time = 0;
    let mut script = Script::new();
    for (i, line) in source.lines().enumerate() {
        let wait = line.strip_prefix("wait ").map(|n| n.parse::<u32>());
        if let Some(Ok(wait)) = wait {
            time += 1_000_000 * u64::from(wait);
        } else if !line.is_empty() && !line.starts_with('#') {
            let action = action(line).ok_or(format!("line {}: not understood: {line}", i + 1))?;
            script.push_back((time, action));
        }
    }
    Ok(script)
}
