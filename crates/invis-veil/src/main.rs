//! The first Veil compiler: PROGRAM.veil to PROGRAM.iasm. docs/LANGUAGE.md describes the
//! language. It goes through each function once and writes it at once: expressions become
//! small trees, statements don't.

use invis_isa::{ALPHABET, GROUP_LENGTH, load};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, process::ExitCode};

const USAGE: &str = "usage: invis-veil PROGRAM.veil -o PROGRAM.iasm";

const STATICS: i64 = 0x100_0000; // arrays and variables outside functions
const STRINGS: i64 = 0x6f0_0000; // texts; the library's own memory follows
const STRINGS_END: i64 = 0x700_0000;
const FRAME_MOST: i64 = 0x1_0000;
const FIRST_REG: i64 = 10; // r10-r28 hold variables, r29 the frame
const LAST_REG: i64 = 28;
const FRAME_REG: i64 = 29;
const LAST_TEMP: i64 = 9;

// A type is a number: its base, 256 for each `many`, and VEILED.
const NUMBER: i64 = 0;
const BYTE: i64 = 1;
const PAIR: i64 = 2;
const QUAD: i64 = 3;
const SIGN: i64 = 4; // what a function of the library says with the zero flag
const SHAPE: i64 = 8; // the first shape
const MANY: i64 = 0x100;
const VEILED: i64 = 0x1_0000;

const KEYWORDS: &str = " v ghost glimpse unseen haunt while drift through from until flee again shape hollow \
    carved summon beyond veiled unveil unguarded as empty is isnt under above and or not plus minus times \
    split rest mask merge clash flip raise sink ";

type Res<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    End,
    Line,
    In,
    Out,
    Name,
    Number,
    Text,
    Put,
    Back,
    Comma,
}

#[derive(Clone)]
struct Token {
    kind: T,
    value: i64,
    text: Vec<u8>,
    file: usize,
    line: i64,
}

impl Token {
    fn name(&self) -> String {
        String::from_utf8_lossy(&self.text).into()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum K {
    Num,
    Local,
    Frame,
    Offset,
    Index,
    Load,
    Bin,
    Flip,
    Call,
    Text,
    Ghost,
    Empty,
    Not,
    And,
    Or,
    Compare,
}

/// Part of an expression. What a, b and c mean depends on the kind.
#[derive(Clone)]
struct Node {
    kind: K,
    ty: i64,
    a: i64,
    b: i64,
    c: i64,
    op: &'static str,
    args: Vec<usize>,
    calls: bool,
    guarded: bool,
    line: i64,
    file: usize,
    len: i64,  // elements of an array, or -1
    room: i64, // the variable that holds that, or -1
}

#[derive(Clone)]
struct Var {
    name: String,
    ty: i64,
    reg: i64, // or -1, and then it is in the frame
    off: i64,
    array: i64, // elements, if it is an array in the frame; or -1
    room: i64,
    fixed: bool,
}

struct Global {
    name: String,
    ty: i64,
    address: i64,
    len: i64, // -1 for a variable
    at: usize, // it is only known after this token
    init: Option<usize>,
}

struct Field {
    name: String,
    ty: i64,
    off: i64,
    len: i64, // -1 if it is one value
}

struct Shape {
    name: String,
    size: i64,
    hides: bool, // a field is veiled
    fields: Vec<Field>,
}

struct Ghost {
    name: String,
    beyond: bool,
    params: Vec<i64>,
    auto: bool, // the last parameter is the length of the one before it
    ret: i64,
    at: usize, // token after the name
    queued: bool,
    used: bool,
}

#[derive(Default)]
struct Compiler {
    tokens: Vec<Token>,
    at: usize,
    files: Vec<String>,    // names of files
    summoned: Vec<String>, // words
    carved: Vec<(String, i64, usize)>, // and the token after which it is known
    shapes: Vec<Shape>,
    ghosts: Vec<Ghost>,
    globals: Vec<Global>,
    vars: Vec<Var>,
    nodes: Vec<Node>,
    queue: Vec<usize>,
    out: String,
    tails: String, // .string data of the function
    strings: Vec<Vec<u8>>,
    strings_end: i64,
    statics_end: i64,
    label: i64,
    text_label: i64,
    inside: bool, // a function
    main_file: usize,
    regs: i64,
    regs_most: i64,
    frame: i64,
    veils: Vec<(i64, i64)>,        // secret places in the frame: offset, size
    static_veils: Vec<(i64, i64)>, // and outside it
    veiled: bool,
    ret: i64,
    end_label: i64,
    loops: Vec<(i64, i64)>, // labels for again and flee
    unguarded: bool,
    ended: bool,
    depth: i64,
    fails: Vec<(i64, i64, usize, &'static str)>,
    file_texts: Vec<i64>,
}

macro_rules! emit {
    ($s:expr, $($arg:tt)*) => {{ let _ = writeln!($s.out, "    {}", format_args!($($arg)*)); }};
}

fn many(ty: i64) -> i64 {
    ty >> 8 & 0xff
}
fn base(ty: i64) -> i64 {
    ty & 0xff
}
fn points(ty: i64) -> bool {
    many(ty) > 0 || base(ty) >= SHAPE
}
fn secret(ty: i64) -> bool {
    ty & VEILED != 0 && !points(ty)
}
/// What a variable is if it gets a value of this type.
fn settled(ty: i64) -> i64 {
    if points(ty) { ty } else { ty & VEILED }
}

impl Compiler {
    // ---- Reading the source ----

    fn fail<A>(&self, message: &str) -> Res<A> {
        let token = &self.tokens[self.at.min(self.tokens.len() - 1)];
        Err(format!("{}:{}: {message}", self.files[token.file], token.line))
    }

    fn read_file(&mut self, path: &Path) -> Res<()> {
        let shown = path.display().to_string();
        let text = fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
        if text.chars().any(|c| !ALPHABET.contains(&c)) {
            return Err(format!("{shown}: it can be seen; hide it with veil"));
        }
        let mut groups = vec![0; text.len() / (GROUP_LENGTH * 3)];
        load(&text, &mut groups).map_err(|e| format!("{shown}: {e}"))?;
        let file = self.files.len();
        self.files.push(shown.clone());
        let mut source = Vec::new();
        let mut at = groups.iter();
        while let Some(&group) = at.next() {
            let value = if group < 80 { group } else { 80 + at.next().copied().unwrap_or(80) };
            source.push(match value {
                0 => b'\n',
                1 => b' ',
                2..=95 => 128 - value,
                _ => return Err(format!("{shown}: this isn't Veil")),
            });
        }
        source.extend(b"\n\0");
        let (mut i, mut line, mut indents) = (0, 0, vec![0]);
        let mut go_on = false;
        while source[i] != 0 {
            line += 1;
            let start = i;
            while source[i] == b' ' {
                i += 1;
            }
            let indent = i - start;
            let first = self.tokens.len();
            while source[i] != b'\n' {
                let from = i;
                let c = source[i];
                let (mut kind, mut value, mut text) = (T::Name, 0, Vec::new());
                let error = |message: &str| Err(format!("{shown}:{line}: {message}"));
                i += 1;
                match c {
                    b' ' => continue,
                    b'<' => kind = T::Put,
                    b'>' => kind = T::Back,
                    b',' => kind = T::Comma,
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                        while source[i].is_ascii_alphanumeric() || source[i] == b'_' {
                            i += 1;
                        }
                        text = source[from..i].to_vec();
                        if text == b"vvv" {
                            while source[i] != b'\n' {
                                i += 1;
                            }
                            continue;
                        }
                    }
                    b'0'..=b'9' => {
                        kind = T::Number;
                        i = from;
                        let hex = c == b'0' && source[i + 1] == b'x';
                        if hex {
                            i += 2;
                        }
                        while source[i].is_ascii_alphanumeric() || source[i] == b'_' {
                            let digit = match source[i] {
                                d @ b'0'..=b'9' => d - b'0',
                                d @ b'a'..=b'f' if hex => d - b'a' + 10,
                                b'_' => {
                                    i += 1;
                                    continue;
                                }
                                _ => return error("this isn't a number"),
                            };
                            value = i64::wrapping_mul(value, if hex { 16 } else { 10 });
                            value = value.wrapping_add(digit.into());
                            i += 1;
                        }
                    }
                    b'"' | b'\'' => {
                        while source[i] != c {
                            let mut byte = source[i];
                            i += 1;
                            if byte == b'\n' {
                                return error("the text doesn't end");
                            }
                            if byte == b'\\' {
                                byte = source[i];
                                i += 1;
                                byte = match byte {
                                    b'n' => b'\n',
                                    b't' => b'\t',
                                    b'r' => b'\r',
                                    b'0' => 0,
                                    b'\\' | b'"' | b'\'' => byte,
                                    b'x' => {
                                        let mut value = 0;
                                        for _ in 0..2 {
                                            let digit = (source[i] as char).to_digit(16);
                                            let Some(digit) = digit else {
                                                return error("\\x needs two digits");
                                            };
                                            value = value * 16 + digit;
                                            i += 1;
                                        }
                                        value as u8
                                    }
                                    _ => return error("no such escape"),
                                };
                            }
                            text.push(byte);
                        }
                        i += 1;
                        if c == b'"' {
                            kind = T::Text;
                        } else {
                            if text.len() != 1 {
                                return error("one character goes between ' and '");
                            }
                            kind = T::Number;
                            value = text[0].into();
                        }
                    }
                    _ => return error("no such mark in Veil"),
                }
                if self.tokens.len() == first && !go_on {
                    if indent > *indents.last().unwrap() {
                        indents.push(indent);
                        self.push(T::In, file, line);
                    }
                    while indent < *indents.last().unwrap() {
                        indents.pop();
                        self.push(T::Out, file, line);
                    }
                    if indent != *indents.last().unwrap() {
                        return error("the indentation fits no line above");
                    }
                }
                self.tokens.push(Token { kind, value, text, file, line });
            }
            i += 1;
            if self.tokens.len() == first {
                continue;
            }
            let last = self.tokens.last().unwrap();
            let word = last.kind == T::Name && [&b"and"[..], b"or", b"plus"].contains(&&last.text[..]);
            go_on = word || last.kind == T::Comma;
            if go_on {
                continue;
            }
            // Read what is summoned here, so that it comes before the rest.
            let len = self.tokens.len();
            if indent == 0 && len >= 2 && self.tokens[len - 2].text == b"summon" {
                let word = self.tokens[len - 1].name();
                self.tokens.truncate(len - 2);
                if !self.summoned.contains(&word) {
                    self.summoned.push(word.clone());
                    let there = find(path, &word).ok_or(format!("{shown}:{line}: there is no {word}.veil"))?;
                    self.read_file(&there)?;
                }
                continue;
            }
            self.push(T::Line, file, line);
        }
        while indents.pop() != Some(0) {
            self.push(T::Out, file, line);
        }
        self.main_file = file;
        Ok(())
    }

    fn push(&mut self, kind: T, file: usize, line: i64) {
        self.tokens.push(Token { kind, value: 0, text: Vec::new(), file, line });
    }

    // ---- Tokens ----

    fn kind(&self) -> T {
        self.tokens[self.at].kind
    }

    fn is(&self, word: &str) -> bool {
        self.kind() == T::Name && self.tokens[self.at].text == word.as_bytes()
    }

    fn take(&mut self, word: &str) -> bool {
        let found = self.is(word);
        self.at += found as usize;
        found
    }

    fn skip(&mut self, kind: T) -> bool {
        let found = self.kind() == kind;
        self.at += found as usize;
        found
    }

    fn expect(&mut self, kind: T, message: &str) -> Res<()> {
        if self.skip(kind) { Ok(()) } else { self.fail(message) }
    }

    fn line_end(&mut self) -> Res<()> {
        self.expect(T::Line, "the line should end here")
    }

    /// A name that isn't a word of the language.
    fn new_name(&mut self) -> Res<String> {
        let name = self.tokens[self.at].name();
        if self.kind() != T::Name || KEYWORDS.contains(&format!(" {name} ")) {
            return self.fail("a name should be here");
        }
        self.at += 1;
        Ok(name)
    }

    /// Goes past the rest of the line and the block below it.
    fn pass(&mut self) {
        let mut depth = 0;
        loop {
            match self.kind() {
                T::In => depth += 1,
                T::Out => depth -= 1,
                _ => {}
            }
            let end = matches!(self.kind(), T::Line | T::Out);
            self.at += 1;
            if end && depth == 0 && self.kind() != T::In {
                return;
            }
        }
    }

    // ---- What is outside functions ----

    /// A type, after `as`.
    fn a_type(&mut self) -> Res<i64> {
        let mut ty = 0;
        if self.take("veiled") {
            ty = VEILED;
        }
        while self.take("many") {
            ty += MANY;
        }
        if many(ty) > 9 {
            return self.fail("that is too many");
        }
        let name = self.tokens[self.at].name();
        ty += match name.as_str() {
            "number" => NUMBER,
            "byte" => BYTE,
            "pair" => PAIR,
            "quad" => QUAD,
            "sign" => SIGN,
            _ => match self.shapes.iter().position(|s| s.name == name) {
                Some(shape) if self.kind() == T::Name => SHAPE + shape as i64,
                _ => return self.fail("a type should be here"),
            },
        };
        self.at += 1;
        Ok(ty)
    }

    /// Bytes of one element.
    fn size(&self, ty: i64) -> i64 {
        match base(ty) {
            _ if many(ty) > 0 => 8,
            BYTE => 1,
            PAIR => 2,
            QUAD => 4,
            shape if shape >= SHAPE => self.shapes[(shape - SHAPE) as usize].size,
            _ => 8,
        }
    }

    /// Bytes of a variable or a field.
    fn width(&self, ty: i64) -> i64 {
        if points(ty) { 8 } else { self.size(ty) }
    }

    /// A number that is known now.
    fn known(&mut self) -> Res<i64> {
        let at = self.at;
        let node = self.any()?;
        if self.nodes[node].kind != K::Num {
            self.at = at;
            return self.fail("this must be known before the program runs");
        }
        Ok(self.nodes[node].a)
    }

    /// Must arrays and shapes of this type be wiped?
    fn hides(&self, ty: i64) -> bool {
        ty & VEILED != 0 || base(ty) >= SHAPE && self.shapes[(base(ty) - SHAPE) as usize].hides
    }

    /// NAME N [as TYPE], after `hollow` or `veiled`: its name, type and length.
    fn array(&mut self, veiled: bool) -> Res<(String, i64, i64)> {
        let name = self.new_name()?;
        let len = self.known()?;
        if len <= 0 || len > 0x1000_0000 {
            return self.fail("an array can't have that length");
        }
        let mut ty = if self.take("as") { self.a_type()? } else { BYTE };
        if self.size(ty) == 0 {
            return self.fail("that shape isn't known yet");
        }
        if veiled {
            ty |= VEILED;
        }
        Ok((name, ty + MANY, len))
    }

    fn signature(&mut self, ghost: usize) -> Res<()> {
        let (mut params, mut auto, mut ret) = (Vec::new(), false, NUMBER);
        if self.kind() == T::Name {
            loop {
                self.new_name()?;
                if params.len() == 6 || auto {
                    return self.fail("there are too many of these");
                }
                let mut ty = NUMBER;
                if self.take("as") {
                    if self.take("length") {
                        auto = true;
                        if params.last().is_none_or(|&ty| many(ty) == 0) {
                            return self.fail("a length comes after an array");
                        }
                    } else {
                        ty = self.a_type()?;
                    }
                }
                params.push(ty);
                if !self.skip(T::Comma) {
                    break;
                }
            }
        }
        if self.skip(T::Back) {
            ret = self.a_type()?;
        }
        self.line_end()?;
        let ghost = &mut self.ghosts[ghost];
        (ghost.params, ghost.auto, ghost.ret) = (params, auto, ret);
        if ret == SIGN && !ghost.beyond {
            self.at -= 2;
            return self.fail("only what comes from beyond gives a sign");
        }
        Ok(())
    }

    fn outside(&mut self) -> Res<()> {
        // First the names of shapes and functions,
        self.at = 0;
        while self.kind() != T::End {
            let beyond = self.is("beyond");
            let file = self.tokens[self.at].file;
            if self.take("shape") {
                let name = self.new_name()?;
                if self.shapes.len() == 240 || self.shapes.iter().any(|s| s.name == name) {
                    return self.fail("there is a shape with this name");
                }
                self.shapes.push(Shape { name, size: 0, hides: false, fields: Vec::new() });
            } else if beyond || self.is("ghost") {
                self.at += 1;
                let name = self.new_name()?;
                let queued = !beyond && file == self.main_file;
                let ghost =
                    Ghost { name, beyond, params: vec![], auto: false, ret: 0, at: self.at, queued, used: false };
                // A program may have its own instead of one from beyond.
                match self.ghosts.iter().position(|g| g.name == ghost.name) {
                    None => self.ghosts.push(ghost),
                    Some(_) if beyond => {}
                    Some(old) if self.ghosts[old].beyond => self.ghosts[old] = ghost,
                    Some(_) => return self.fail("there is a ghost with this name"),
                }
            }
            self.pass();
        }
        // then numbers, shapes and signatures,
        self.at = 0;
        while self.kind() != T::End {
            let at = self.at;
            if self.take("carved") {
                let name = self.new_name()?;
                if self.carved.iter().any(|c| c.0 == name) {
                    return self.fail("that name is carved already");
                }
                let value = self.known()?;
                self.line_end()?;
                self.carved.push((name, value, self.at));
                continue;
            } else if self.take("shape") {
                let name = self.new_name()?;
                let shape = self.shapes.iter().position(|s| s.name == name).unwrap();
                self.line_end()?;
                self.expect(T::In, "a shape has fields below it")?;
                let mut off = 0;
                while !self.skip(T::Out) {
                    let veiled = self.is("veiled");
                    let field = if veiled || self.is("hollow") {
                        self.at += 1;
                        let (name, ty, len) = self.array(veiled)?;
                        Field { name, ty, off, len }
                    } else {
                        let name = self.tokens[self.at].name();
                        self.expect(T::Name, "a field should be here")?;
                        let ty = if self.take("as") { self.a_type()? } else { NUMBER };
                        Field { name, ty, off, len: -1 }
                    };
                    self.line_end()?;
                    let fields = &self.shapes[shape].fields;
                    if fields.iter().any(|f| f.name == field.name) {
                        self.at -= 1;
                        return self.fail("the shape has that field already");
                    }
                    off += if field.len < 0 { self.width(field.ty) } else { self.size(field.ty - MANY) * field.len };
                    self.shapes[shape].hides |= if field.len < 0 { secret(field.ty) } else { self.hides(field.ty) };
                    self.shapes[shape].fields.push(field);
                }
                self.shapes[shape].size = off;
                continue;
            } else if self.is("ghost") || self.is("beyond") {
                self.at += 2;
                if let Some(ghost) = self.ghosts.iter().position(|g| g.at == self.at) {
                    self.signature(ghost)?;
                }
                self.at = at;
            }
            self.pass();
        }
        // then variables and arrays.
        self.at = 0;
        while self.kind() != T::End {
            let name = self.tokens[self.at].name();
            match name.as_str() {
                "carved" | "shape" | "beyond" => {
                    self.pass();
                    continue;
                }
                "ghost" => {
                    self.pass();
                    continue;
                }
                "hollow" | "veiled" => {
                    self.at += 1;
                    let (name, ty, len) = self.array(name == "veiled")?;
                    self.no_global(&name)?;
                    let size = self.size(ty - MANY) * len;
                    let address = self.room(size)?;
                    if self.hides(ty) {
                        self.static_veils.push((address, size));
                    }
                    self.globals.push(Global { name, ty, address, len, at: self.at, init: None });
                }
                _ => {
                    let name = self.new_name()?;
                    self.no_global(&name)?;
                    self.expect(T::Put, "only <, and what makes things, goes outside a ghost")?;
                    let node = self.expression()?;
                    let ty = settled(self.nodes[node].ty);
                    let address = self.room(8)?;
                    if secret(ty) {
                        self.static_veils.push((address, 8));
                    }
                    self.globals.push(Global { name, ty, address, len: -1, at: self.at, init: Some(node) });
                }
            }
            self.line_end()?;
        }
        Ok(())
    }

    /// The variable or array outside functions, made above, with this name.
    fn global(&self, name: &str) -> Option<usize> {
        self.globals.iter().position(|g| g.name == name && g.at <= self.at)
    }

    fn carved(&self, name: &str) -> Option<i64> {
        self.carved.iter().find(|c| c.0 == name && c.2 <= self.at).map(|c| c.1)
    }

    fn no_global(&self, name: &str) -> Res<()> {
        if self.globals.iter().any(|g| g.name == name) {
            return self.fail("this name is in use already");
        }
        Ok(())
    }

    /// Memory outside the frame.
    fn room(&mut self, size: i64) -> Res<i64> {
        let address = self.statics_end;
        self.statics_end += size + 7 & !7;
        if self.statics_end > STRINGS {
            return self.fail("that is more memory than there is");
        }
        Ok(address)
    }

    // ---- Expressions ----

    fn node(&mut self, kind: K, ty: i64, a: i64, b: i64) -> usize {
        let token = &self.tokens[self.at.min(self.tokens.len() - 1)];
        let (line, file) = (token.line, token.file);
        let (args, calls) = (Vec::new(), false);
        let guarded = !self.unguarded;
        self.nodes.push(Node { kind, ty, a, b, c: 0, op: "", args, calls, guarded, line, file, len: -1, room: -1 });
        self.nodes.len() - 1
    }

    fn number(&mut self, value: i64) -> usize {
        self.node(K::Num, NUMBER, value, 0)
    }

    fn ty(&self, node: usize) -> i64 {
        self.nodes[node].ty
    }

    /// The address `off` bytes after another.
    fn offset(&mut self, node: usize, off: i64, ty: i64) -> usize {
        let Node { kind, a, calls, .. } = self.nodes[node];
        match kind {
            K::Num | K::Frame => self.node(kind, ty, a + off, 0),
            _ => {
                let new = self.node(K::Offset, ty, node as i64, off);
                self.nodes[new].calls = calls;
                new
            }
        }
    }

    /// The value at an address.
    fn load(&mut self, node: usize, ty: i64) -> usize {
        let new = self.node(K::Load, ty, node as i64, self.width(ty));
        self.nodes[new].calls = self.nodes[node].calls;
        new
    }

    /// Two values and what is done with them. Known ones are calculated at once.
    fn pair(&mut self, op: &'static str, mut a: usize, mut b: usize) -> Res<usize> {
        let (ta, tb) = (self.ty(a), self.ty(b));
        let mut ty = if secret(ta) || secret(tb) { VEILED } else { NUMBER };
        let divides = op == "split" || op == "rest";
        if divides && ty != 0 {
            return self.fail("a veiled value can't be split: that takes a time that tells");
        }
        if op == "plus" && many(tb) > 0 && many(ta) == 0 {
            (a, b) = (b, a);
        }
        // So many bytes further on it is still the same text.
        let ta = self.ty(a);
        if (op == "plus" || op == "minus") && ta & !VEILED == MANY + BYTE && !points(self.ty(b)) && ty == 0 {
            ty = ta;
        }
        let (x, y) = (self.nodes[a].a, self.nodes[b].a);
        let (known_a, known_b) = (self.nodes[a].kind == K::Num, self.nodes[b].kind == K::Num);
        if divides && known_b && y == 0 {
            return self.fail("this divides by 0");
        }
        if known_a && known_b {
            let value = match op {
                "plus" => x.wrapping_add(y),
                "minus" => x.wrapping_sub(y),
                "times" => x.wrapping_mul(y),
                "split" => x.wrapping_div(y),
                "rest" => x.wrapping_rem(y),
                "mask" => x & y,
                "merge" => x | y,
                "clash" => x ^ y,
                "raise" => x.wrapping_shl(y as u32),
                _ => (x as u64).wrapping_shr(y as u32) as i64,
            };
            return Ok(self.node(K::Num, ty, value, 0));
        }
        if known_a && matches!(op, "plus" | "times" | "mask" | "merge" | "clash") {
            (a, b) = (b, a);
        }
        let new = self.node(K::Bin, ty, a as i64, b as i64);
        self.nodes[new].op = op;
        self.nodes[new].calls = self.nodes[a].calls || self.nodes[b].calls;
        Ok(new)
    }

    fn expression(&mut self) -> Res<usize> {
        let node = self.any()?;
        if self.take("as") {
            let ty = self.a_type()?;
            let old = self.ty(node);
            if old & VEILED > ty & VEILED {
                return self.fail("this is veiled; only unveil can change that");
            }
            if secret(old) && points(ty) {
                return self.fail("a veiled value can't be an address");
            }
            if base(ty) == SIGN {
                return self.fail("only what comes from beyond gives a sign");
            }
            let node = self.plain(node);
            self.nodes[node].ty = settled(ty);
            return Ok(node);
        }
        Ok(node)
    }

    /// The same value, with a type that can be changed.
    fn plain(&mut self, node: usize) -> usize {
        if self.nodes[node].kind != K::Load && self.nodes[node].ty != SIGN {
            self.nodes[node].len = -1;
            self.nodes[node].room = -1;
            return node;
        }
        self.offset_always(node)
    }

    fn offset_always(&mut self, node: usize) -> usize {
        let new = self.node(K::Offset, NUMBER, node as i64, 0);
        self.nodes[new].calls = self.nodes[node].calls;
        new
    }

    fn both(&mut self, kind: K, a: usize, b: usize) -> Res<usize> {
        if secret(self.ty(a)) || secret(self.ty(b)) {
            return self.fail("a veiled value can't decide anything");
        }
        let new = self.node(kind, NUMBER, a as i64, b as i64);
        self.nodes[new].calls = self.nodes[a].calls || self.nodes[b].calls;
        Ok(new)
    }

    fn any(&mut self) -> Res<usize> {
        let mut node = self.all()?;
        while self.take("or") {
            let other = self.all()?;
            node = self.both(K::Or, node, other)?;
        }
        Ok(node)
    }

    fn all(&mut self) -> Res<usize> {
        let mut node = self.not()?;
        while self.take("and") {
            let other = self.not()?;
            node = self.both(K::And, node, other)?;
        }
        Ok(node)
    }

    fn not(&mut self) -> Res<usize> {
        if self.take("not") {
            let node = self.not()?;
            return self.both(K::Not, node, node);
        }
        let node = self.sum()?;
        let op = if self.take("is") {
            "is"
        } else if self.take("isnt") {
            if self.take("under") {
                "least"
            } else if self.take("above") {
                "most"
            } else {
                "isnt"
            }
        } else if self.take("under") {
            "under"
        } else if self.take("above") {
            "above"
        } else {
            return Ok(node);
        };
        let other = self.sum()?;
        if secret(self.ty(node)) || secret(self.ty(other)) {
            return self.fail("a veiled value can't be compared");
        }
        let new = self.both(K::Compare, node, other)?;
        self.nodes[new].op = op;
        Ok(new)
    }

    fn one_of(&mut self, words: &[&'static str]) -> Option<&'static str> {
        words.iter().copied().find(|word| self.take(word))
    }

    fn sum(&mut self) -> Res<usize> {
        let mut node = self.product()?;
        while let Some(op) = self.one_of(&["plus", "minus", "merge", "clash"]) {
            let other = self.product()?;
            node = self.pair(op, node, other)?;
        }
        Ok(node)
    }

    fn product(&mut self) -> Res<usize> {
        let mut node = self.term()?;
        while let Some(op) = self.one_of(&["times", "split", "rest", "mask", "raise", "sink"]) {
            let other = self.term()?;
            node = self.pair(op, node, other)?;
        }
        Ok(node)
    }

    fn term(&mut self) -> Res<usize> {
        if self.take("minus") {
            let node = self.term()?;
            let zero = self.number(0);
            return self.pair("minus", zero, node);
        }
        if self.take("flip") {
            let node = self.term()?;
            let Node { kind, ty, a, calls, .. } = self.nodes[node];
            if kind == K::Num {
                return Ok(self.number(!a));
            }
            let new = self.node(K::Flip, if secret(ty) { VEILED } else { NUMBER }, node as i64, 0);
            self.nodes[new].calls = calls;
            return Ok(new);
        }
        if self.take("unveil") {
            let node = self.term()?;
            let ty = self.ty(node) & !VEILED;
            if self.nodes[node].kind == K::Load {
                let node = self.offset_always(node);
                self.nodes[node].ty = ty;
                return Ok(node);
            }
            self.nodes[node].ty = ty;
            return Ok(node);
        }
        self.place()
    }

    /// Something with fields and elements after it.
    fn place(&mut self) -> Res<usize> {
        let mut node = self.thing()?;
        while self.take("v") {
            let Node { ty, len, room, calls, .. } = self.nodes[node];
            let veil = ty & VEILED;
            if many(ty) == 0 && base(ty) >= SHAPE {
                let name = self.tokens[self.at].name();
                let shape = &self.shapes[(base(ty) - SHAPE) as usize];
                let Some(field) = shape.fields.iter().find(|f| f.name == name && self.kind() == T::Name) else {
                    let message = format!("{} has no such field", shape.name);
                    return self.fail(&message);
                };
                let (ty, off, len) = (field.ty | veil, field.off, field.len);
                self.at += 1;
                node = self.offset(node, off, ty);
                if len < 0 {
                    node = self.load(node, ty);
                } else {
                    self.nodes[node].len = len;
                }
                continue;
            }
            if many(ty) == 0 {
                return self.fail("this has nothing in it: it isn't an array or a shape");
            }
            let index = self.thing()?;
            if secret(self.ty(index)) {
                return self.fail("a veiled value can't choose an element");
            }
            let element = ty - MANY;
            let size = self.size(element);
            if self.nodes[index].kind == K::Num && (len >= 0 || room < 0) {
                let at = self.nodes[index].a;
                if len >= 0 && !(0..len).contains(&at) {
                    return self.fail("there is no such element");
                }
                node = self.offset(node, at * size, element);
            } else {
                let array = node;
                node = self.node(K::Index, element, array as i64, index as i64);
                let calls = calls || self.nodes[index].calls;
                let new = &mut self.nodes[node];
                (new.c, new.calls) = (size, calls);
                if new.guarded {
                    (new.len, new.room) = (len, room);
                }
            }
            if many(element) > 0 || base(element) < SHAPE {
                let bounds = node;
                node = self.load(bounds, element);
            } else if self.nodes[node].kind == K::Index {
                // Its length is for the check only, not that of what is found there.
                node = self.offset_always(node);
                self.nodes[node].ty = element;
            }
        }
        Ok(node)
    }

    fn thing(&mut self) -> Res<usize> {
        let token = self.tokens[self.at].clone();
        match token.kind {
            T::Number => {
                self.at += 1;
                Ok(self.number(token.value))
            }
            T::Text => {
                self.at += 1;
                let address = self.text(&token.text)?;
                let node = self.node(K::Num, MANY + BYTE, address, 0);
                self.nodes[node].len = token.text.len() as i64;
                Ok(node)
            }
            T::Put => {
                self.at += 1;
                let node = self.expression()?;
                self.expect(T::Back, "a > should end what < began")?;
                Ok(node)
            }
            _ if self.take("empty") => {
                let ty = self.a_type()?;
                if many(ty) > 0 || base(ty) < SHAPE {
                    return self.fail("only a shape can be empty");
                }
                let size = self.size(ty);
                if !self.inside {
                    let address = self.room(size)?;
                    if self.hides(ty) {
                        self.static_veils.push((address, size));
                    }
                    return Ok(self.node(K::Num, ty, address, 0));
                }
                let off = self.frame_room(size, ty)?;
                let node = self.node(K::Empty, ty, off, size);
                self.nodes[node].calls = true;
                Ok(node)
            }
            _ if self.take("ghost") => {
                let name = self.new_name()?;
                let Some(ghost) = self.ghosts.iter().position(|g| g.name == name) else {
                    self.at -= 1;
                    return self.fail("there is no such ghost");
                };
                self.need(ghost);
                Ok(self.node(K::Ghost, NUMBER, ghost as i64, 0))
            }
            _ if self.take("carved") => {
                let token = self.tokens[self.at].clone();
                self.expect(T::Text, "a text should be here")?;
                self.text_label += 1;
                let label = self.text_label;
                let _ = writeln!(self.tails, "t.{label}: .string \"{}\"", shown(&token.text));
                Ok(self.node(K::Text, NUMBER, label, 0))
            }
            _ => {
                let name = self.new_name()?;
                if let Some(var) = self.vars.iter().rposition(|v| v.name == name) {
                    return Ok(self.variable(var));
                }
                if let Some(global) = self.global(&name) {
                    let Global { ty, address, len, .. } = self.globals[global];
                    let node = self.node(K::Num, ty, address, 0);
                    if len < 0 {
                        return Ok(self.load(node, ty));
                    }
                    self.nodes[node].len = len;
                    return Ok(node);
                }
                if let Some(value) = self.carved(&name) {
                    return Ok(self.number(value));
                }
                if let Some(ghost) = self.ghosts.iter().position(|g| g.name == name) {
                    return self.call(ghost, false);
                }
                self.at -= 1;
                self.fail(&format!("nothing is named {name}"))
            }
        }
    }

    fn variable(&mut self, var: usize) -> usize {
        let Var { ty, off, array, room, .. } = self.vars[var];
        if array >= 0 {
            let node = self.node(K::Frame, ty, off, 0);
            self.nodes[node].len = array;
            return node;
        }
        let node = self.node(K::Local, ty, var as i64, 0);
        self.nodes[node].room = room;
        node
    }

    fn need(&mut self, ghost: usize) {
        self.ghosts[ghost].used = true;
        if !self.ghosts[ghost].queued {
            self.ghosts[ghost].queued = true;
            if !self.ghosts[ghost].beyond {
                self.queue.push(ghost);
            }
        }
    }

    /// The arguments, after the name: as many as it has parameters. In a call that is a line
    /// of its own (`whole`) each can be any expression.
    fn call(&mut self, ghost: usize, whole: bool) -> Res<usize> {
        if !self.inside {
            self.at -= 1;
            return self.fail("a ghost can only be called from a ghost");
        }
        self.need(ghost);
        let name = self.ghosts[ghost].name.clone();
        let (params, auto) = (self.ghosts[ghost].params.clone(), self.ghosts[ghost].auto);
        let mut args = Vec::new();
        for (i, &param) in params.iter().enumerate() {
            if i > 0 && !self.skip(T::Comma) {
                let Node { len, room, .. } = self.nodes[args[i - 1]];
                if auto && i == params.len() - 1 && len >= 0 {
                    args.push(self.number(len));
                    break;
                }
                if auto && i == params.len() - 1 && room >= 0 {
                    args.push(self.variable(room as usize));
                    break;
                }
                return self.fail(&format!("{name} needs {} values", params.len()));
            }
            if matches!(self.kind(), T::Line | T::Back | T::Comma) {
                return self.fail(&format!("{name} needs {} values", params.len()));
            }
            let arg = if whole { self.expression()? } else { self.term()? };
            self.fits(param, arg)?;
            args.push(arg);
        }
        let sums = ["plus", "minus", "merge", "clash", "times", "split", "rest", "mask", "raise", "sink"];
        if !whole && args.len() > 1 && sums.iter().any(|word| self.is(word)) {
            // Does it belong to the last value or to the result?
            return self.fail("< and > should show what this belongs to");
        }
        let node = self.node(K::Call, self.ghosts[ghost].ret, ghost as i64, 0);
        self.nodes[node].args = args;
        self.nodes[node].calls = true;
        Ok(node)
    }

    /// Can a place of this type get that value?
    fn fits(&self, to: i64, node: usize) -> Res<()> {
        let from = self.ty(node);
        if from & VEILED != 0 && to & VEILED == 0 {
            return self.fail("this would show a veiled value; unveil it if that is meant");
        }
        if points(to) && secret(from) {
            return self.fail("a veiled value can't be an address");
        }
        if points(to) && points(from) && (to ^ from) & !VEILED != 0 {
            return self.fail("this is of another type");
        }
        Ok(())
    }

    /// The address of a text, which the program unpacks when it starts.
    fn text(&mut self, text: &[u8]) -> Res<i64> {
        let address = self.strings_end;
        self.strings_end += text.len() as i64 + 1;
        if self.strings_end > STRINGS_END {
            return self.fail("there is too much text");
        }
        self.strings.push(text.to_vec());
        Ok(address)
    }

    // ---- Writing assembly ----

    fn new_label(&mut self) -> i64 {
        self.label += 1;
        self.label
    }

    fn mark(&mut self, label: i64) {
        let _ = writeln!(self.out, "j.{label}:");
    }

    fn jump(&mut self, how: &str, label: i64) {
        emit!(self, "{how} j.{label}");
    }

    /// A register for a step of an expression.
    fn temp(&self, reg: i64) -> Res<()> {
        if reg > LAST_TEMP {
            return self.fail("this is too much for one line; give a part a name");
        }
        Ok(())
    }

    /// Where a check goes if it fails.
    fn failure(&mut self, node: usize, how: &'static str) -> i64 {
        let Node { line, file, .. } = self.nodes[node];
        self.failure_at(line, file, how)
    }

    fn failure_at(&mut self, line: i64, file: usize, how: &'static str) -> i64 {
        if let Some(&(label, l, f, h)) = self.fails.last()
            && (l, f, h) == (line, file, how)
        {
            return label;
        }
        let label = self.new_label();
        self.fails.push((label, line, file, how));
        label
    }

    /// Writes code that leaves the value in some register: that of a variable, or `t`.
    /// Only registers from `t` to the last temporary one change.
    fn operand(&mut self, node: usize, t: i64) -> Res<i64> {
        if self.nodes[node].kind == K::Local {
            let reg = self.vars[self.nodes[node].a as usize].reg;
            if reg >= 0 {
                return Ok(reg);
            }
        }
        self.value(node, t, t)?;
        Ok(t)
    }

    /// Two operands; a call in the second may not spoil the first.
    fn operands(&mut self, a: usize, b: usize, t: i64) -> Res<(i64, i64)> {
        let ra = self.operand(a, t)?;
        if ra != t {
            return Ok((ra, self.operand(b, t)?));
        }
        if !self.nodes[b].calls {
            return Ok((ra, self.operand(b, t + 1)?));
        }
        emit!(self, "PUSH r{t}");
        let rb = self.operand(b, t + 1)?;
        emit!(self, "POP r{t}");
        Ok((ra, rb))
    }

    /// Writes code for an address: a register, or -1 for none, and what to add to it.
    fn address(&mut self, node: usize, t: i64) -> Res<(i64, i64)> {
        let Node { kind, a, b, c, len, room, .. } = self.nodes[node];
        match kind {
            K::Num => Ok((-1, a)),
            K::Frame => Ok((FRAME_REG, a)),
            K::Offset => {
                let (reg, off) = self.address(a as usize, t)?;
                Ok((reg, off + b))
            }
            K::Index => {
                let (reg, off) = self.address(a as usize, t)?;
                let ti = if reg == t { t + 1 } else { t };
                self.temp(ti + 1)?;
                let saved = reg == t && self.nodes[b as usize].calls;
                if saved {
                    emit!(self, "PUSH r{t}");
                }
                let mut index = self.operand(b as usize, ti)?;
                if saved {
                    emit!(self, "POP r{t}");
                }
                if len >= 0 {
                    let fail = self.failure(node, "index");
                    emit!(self, "CMPI r{index}, {len}");
                    self.jump("JNC", fail);
                } else if room >= 0 {
                    let fail = self.failure(node, "index");
                    let var = self.node(K::Local, NUMBER, room, 0);
                    let most = self.operand(var, ti + 1)?;
                    emit!(self, "CMP r{index}, r{most}");
                    self.jump("JNC", fail);
                }
                if c > 1 {
                    let two = c & (c - 1) == 0;
                    emit!(self, "LIT r{}, {}", ti + 1, if two { c.trailing_zeros().into() } else { c });
                    emit!(self, "{} r{ti}, r{index}, r{}", if two { "SHL" } else { "MUL" }, ti + 1);
                    index = ti;
                }
                if reg < 0 {
                    return Ok((index, off));
                }
                emit!(self, "ADD r{t}, r{reg}, r{index}");
                Ok((t, off))
            }
            _ => Ok((self.operand(node, t)?, 0)),
        }
    }

    fn literal(&mut self, reg: i64, value: i64) {
        if value == 0 {
            emit!(self, "CLEAR r{reg}");
        } else {
            emit!(self, "LIT r{reg}, {value}");
        }
    }

    /// Writes code that puts the value in register `to`. Changes only that one, at the very
    /// end, and those from `t` on.
    fn value(&mut self, node: usize, t: i64, to: i64) -> Res<()> {
        self.temp(t)?;
        let Node { kind, a, b, op, ty, guarded, .. } = self.nodes[node];
        match kind {
            K::Num => self.literal(to, a),
            K::Local => {
                let Var { reg, off, .. } = self.vars[a as usize];
                if reg < 0 {
                    emit!(self, "LOAD64 r{to}, r{FRAME_REG}, {off}");
                } else if reg != to {
                    emit!(self, "MOV r{to}, r{reg}");
                }
            }
            K::Frame | K::Offset | K::Index => {
                let (reg, off) = self.address(node, t)?;
                if reg < 0 {
                    self.literal(to, off);
                } else if off != 0 {
                    emit!(self, "ADDI r{to}, r{reg}, {off}");
                } else if reg != to {
                    emit!(self, "MOV r{to}, r{reg}");
                }
            }
            K::Load => {
                let (mut reg, mut off) = self.address(a as usize, t)?;
                if reg < 0 {
                    self.literal(t, off);
                    (reg, off) = (t, 0);
                }
                emit!(self, "LOAD{} r{to}, r{reg}, {off}", b * 8);
            }
            K::Bin => {
                let (a, b) = (a as usize, b as usize);
                let known = self.nodes[b].kind == K::Num;
                let n = self.nodes[b].a;
                if known && (op == "plus" || op == "minus") {
                    let reg = self.operand(a, t)?;
                    let step = if op == "plus" { "INC" } else { "DEC" };
                    if n == 1 && reg == to {
                        emit!(self, "{step} r{to}");
                        return Ok(());
                    }
                    if op == "plus" && n >= 0 {
                        emit!(self, "ADDI r{to}, r{reg}, {n}");
                        return Ok(());
                    }
                }
                if op == "minus" && self.nodes[a].kind == K::Num && self.nodes[a].a == 0 {
                    let reg = self.operand(b, t)?;
                    emit!(self, "NEG r{to}, r{reg}");
                    return Ok(());
                }
                let (ra, rb) = if known && (op == "plus" || op == "minus") {
                    // The first one is there already.
                    let local = self.nodes[a].kind == K::Local;
                    let reg = if local { self.vars[self.nodes[a].a as usize].reg } else { -1 };
                    let ra = if reg >= 0 { reg } else { t };
                    let tb = if ra == t { t + 1 } else { t };
                    (ra, self.operand(b, tb)?)
                } else {
                    self.operands(a, b, t)?
                };
                let name = match op {
                    "plus" => "ADD",
                    "minus" => "SUB",
                    "times" => "MUL",
                    "split" => "DIVS",
                    "rest" => "MODS",
                    "mask" => "AND",
                    "merge" => "OR",
                    "clash" => "XOR",
                    "raise" => "SHL",
                    _ => "SHR",
                };
                if (op == "split" || op == "rest") && !known && guarded {
                    let fail = self.failure(node, "divide");
                    emit!(self, "CMPI r{rb}, 0");
                    self.jump("JZ", fail);
                }
                emit!(self, "{name} r{to}, r{ra}, r{rb}");
            }
            K::Flip => {
                let reg = self.operand(a as usize, t)?;
                emit!(self, "NOT r{to}, r{reg}");
            }
            K::Text => emit!(self, "LEA r{to}, t.{a}"),
            K::Ghost => {
                let name = self.ghosts[a as usize].name.clone();
                emit!(self, "LEA r{to}, {name}");
            }
            K::Empty => {
                self.clear(a, b);
                emit!(self, "ADDI r{to}, r{FRAME_REG}, {a}");
            }
            K::Call => {
                self.write_call(node)?;
                if base(ty) == SIGN && !points(ty) {
                    emit!(self, "CLEAR r0");
                    emit!(self, "LIT r1, 1");
                    emit!(self, "CMOVZ r0, r1");
                }
                if to != 0 {
                    emit!(self, "MOV r{to}, r0");
                }
            }
            K::Not | K::And | K::Or | K::Compare => {
                let (no, end) = (self.new_label(), self.new_label());
                self.decide(node, t, no, false)?;
                emit!(self, "LIT r{to}, 1");
                self.jump("JMP", end);
                self.mark(no);
                emit!(self, "CLEAR r{to}");
                self.mark(end);
            }
        }
        Ok(())
    }

    /// Clears part of the frame.
    fn clear(&mut self, off: i64, size: i64) {
        emit!(self, "ADDI r1, r{FRAME_REG}, {off}");
        emit!(self, "LIT r2, {size}");
        emit!(self, "CALL veil_clear");
    }

    fn write_call(&mut self, node: usize) -> Res<()> {
        let args = self.nodes[node].args.clone();
        // Those before the last one with a call wait on the stack, unless they can come later.
        let simple = |node: &Node| node.kind == K::Num || node.kind == K::Local;
        let last = args.iter().rposition(|&arg| self.nodes[arg].calls);
        let mut waiting = Vec::new();
        if let Some(last) = last {
            for (i, &arg) in args.iter().enumerate().take(last) {
                if !simple(&self.nodes[arg]) {
                    let reg = self.operand(arg, 1)?;
                    emit!(self, "PUSH r{reg}");
                    waiting.push(i);
                }
            }
            self.value(args[last], 1, last as i64 + 1)?;
            for &i in waiting.iter().rev() {
                emit!(self, "POP r{}", i + 1);
            }
        }
        for (i, &arg) in args.iter().enumerate() {
            if Some(i) != last && !waiting.contains(&i) {
                self.value(arg, i as i64 + 1, i as i64 + 1)?;
            }
        }
        let name = self.ghosts[self.nodes[node].a as usize].name.clone();
        emit!(self, "CALL {name}");
        Ok(())
    }

    /// Jumps to the label if the value, as a condition, is `sense`; goes on otherwise.
    fn decide(&mut self, node: usize, t: i64, label: i64, sense: bool) -> Res<()> {
        let Node { kind, a, b, op, ty, .. } = self.nodes[node];
        let (a, b) = (a as usize, b as usize);
        match kind {
            K::Not => self.decide(a, t, label, !sense),
            K::And | K::Or if sense == (kind == K::Or) => {
                self.decide(a, t, label, sense)?;
                self.decide(b, t, label, sense)
            }
            K::And | K::Or => {
                let skip = self.new_label();
                self.decide(a, t, skip, !sense)?;
                self.decide(b, t, label, sense)?;
                self.mark(skip);
                Ok(())
            }
            K::Compare => {
                if self.nodes[b].kind == K::Num {
                    let ra = self.operand(a, t)?;
                    let value = self.nodes[b].a;
                    emit!(self, "CMPI r{ra}, {value}");
                } else {
                    let (ra, rb) = self.operands(a, b, t)?;
                    emit!(self, "CMP r{ra}, r{rb}");
                }
                let how = match (op, sense) {
                    ("is", true) | ("isnt", false) => "JZ",
                    ("is", false) | ("isnt", true) => "JNZ",
                    ("under", true) | ("least", false) => "JL",
                    ("under", false) | ("least", true) => "JGE",
                    ("above", true) | ("most", false) => "JG",
                    _ => "JLE",
                };
                self.jump(how, label);
                Ok(())
            }
            K::Call if ty == SIGN => {
                self.write_call(node)?;
                self.jump(if sense { "JZ" } else { "JNZ" }, label);
                Ok(())
            }
            _ => {
                let reg = self.operand(node, t)?;
                emit!(self, "CMPI r{reg}, 0");
                self.jump(if sense { "JNZ" } else { "JZ" }, label);
                Ok(())
            }
        }
    }

    // ---- Statements ----

    fn frame_room(&mut self, size: i64, ty: i64) -> Res<i64> {
        let off = self.frame;
        self.frame += size + 7 & !7;
        if self.frame > FRAME_MOST {
            return self.fail("that is too much for a ghost; put it outside");
        }
        if self.hides(ty) {
            self.veils.push((off, size));
            self.veiled = true;
        }
        Ok(off)
    }

    fn new_var(&mut self, name: &str, ty: i64) -> Res<usize> {
        let (mut reg, mut off) = (-1, 0);
        if self.regs <= LAST_REG {
            reg = self.regs;
            self.regs += 1;
            self.regs_most = self.regs_most.max(self.regs);
        } else {
            off = self.frame_room(8, if secret(ty) { VEILED } else { 0 })?;
        }
        self.veiled |= ty & VEILED != 0;
        self.vars.push(Var { name: name.into(), ty, reg, off, array: -1, room: -1, fixed: false });
        Ok(self.vars.len() - 1)
    }

    /// Variables made since then are gone.
    fn fade(&mut self, mark: usize) {
        for var in self.vars.drain(mark..) {
            if var.reg >= 0 {
                self.regs -= 1;
            }
        }
    }

    fn put(&mut self, var: usize, node: usize) -> Res<()> {
        let Var { reg, off, .. } = self.vars[var];
        if reg >= 0 {
            return self.value(node, 1, reg);
        }
        let from = self.operand(node, 1)?;
        emit!(self, "STORE64 r{FRAME_REG}, {off}, r{from}");
        Ok(())
    }

    fn block(&mut self) -> Res<()> {
        self.expect(T::In, "what belongs to the line above should be indented")?;
        let mark = self.vars.len();
        self.depth += 1;
        while !self.skip(T::Out) {
            self.ended = false;
            self.statement()?;
        }
        self.depth -= 1;
        self.fade(mark);
        Ok(())
    }

    /// Is there a < here that no > ends?
    fn puts(&self) -> bool {
        let (mut at, mut depth) = (self.at, 0);
        loop {
            match self.tokens[at].kind {
                T::Put => depth += 1,
                T::Back => {
                    depth -= 1;
                    if depth == 0 {
                        return false;
                    }
                }
                T::Line => return depth > 0,
                _ if depth == 0 => return false,
                _ => {}
            }
            at += 1;
        }
    }

    fn condition(&mut self) -> Res<usize> {
        let node = self.expression()?;
        if secret(self.ty(node)) {
            return self.fail("a veiled value can't decide anything");
        }
        self.line_end()?;
        Ok(node)
    }

    fn statement(&mut self) -> Res<()> {
        if self.skip(T::Back) {
            let node = if self.kind() == T::Line { self.number(0) } else { self.expression()? };
            self.fits(self.ret, node)?;
            self.line_end()?;
            self.value(node, 1, 0)?;
            if self.depth > 1 || self.kind() != T::Out {
                let end = self.end_label;
                self.jump("JMP", end);
            }
            self.ended = true;
        } else if self.take("glimpse") {
            let end = self.new_label();
            let mut all_ended = true;
            loop {
                let next = self.new_label();
                let node = self.condition()?;
                self.decide(node, 1, next, false)?;
                self.block()?;
                all_ended &= self.ended;
                if !self.is("unseen") {
                    self.mark(next);
                    all_ended = false;
                    break;
                }
                if !self.ended {
                    self.jump("JMP", end);
                }
                self.mark(next);
                self.at += 1;
                if self.skip(T::Line) {
                    self.block()?;
                    all_ended &= self.ended;
                    break;
                }
            }
            self.mark(end);
            self.ended = all_ended;
        } else if self.take("haunt") {
            let (top, out) = (self.new_label(), self.new_label());
            self.mark(top);
            if self.take("while") {
                let node = self.condition()?;
                self.decide(node, 1, out, false)?;
            } else {
                self.line_end()?;
            }
            self.round(top, out)?;
            self.jump("JMP", top);
            self.mark(out);
            self.ended = false;
        } else if self.take("drift") {
            self.drift()?;
            self.ended = false;
        } else if self.is("flee") || self.is("again") {
            let Some(&(again, flee)) = self.loops.last() else {
                return self.fail("there is no loop here");
            };
            let label = if self.take("flee") {
                flee
            } else {
                self.at += 1;
                again
            };
            self.line_end()?;
            self.jump("JMP", label);
            self.ended = true;
        } else if self.is("hollow") || self.is("veiled") {
            let veiled = self.is("veiled");
            self.at += 1;
            let (name, ty, len) = self.array(veiled)?;
            self.line_end()?;
            let size = self.size(ty - MANY) * len;
            self.at -= 1;
            let off = self.frame_room(size, ty)?;
            self.at += 1;
            self.vars.push(Var { name, ty, reg: -1, off, array: len, room: -1, fixed: true });
            self.clear(off, size);
        } else if self.take("unguarded") {
            self.line_end()?;
            let old = std::mem::replace(&mut self.unguarded, true);
            self.block()?;
            self.unguarded = old;
        } else {
            self.assign_or_call()?;
        }
        Ok(())
    }

    /// The block of a loop.
    fn round(&mut self, again: i64, flee: i64) -> Res<()> {
        self.loops.push((again, flee));
        self.block()?;
        self.loops.pop();
        Ok(())
    }

    fn assign_or_call(&mut self) -> Res<()> {
        self.at += 1;
        let simple = self.puts();
        self.at -= 1;
        if simple && self.kind() == T::Name {
            let name = self.new_name()?;
            let var = self.vars.iter().rposition(|v| v.name == name);
            let global = self.global(&name);
            if var.is_some() || global.is_none() {
                if var.is_none() && self.carved(&name).is_some() {
                    self.at -= 1;
                    return self.fail("what is carved can't change");
                }
                if var.is_some_and(|var| self.vars[var].fixed) {
                    self.at -= 1;
                    return self.fail("an array, or the length of one, can't change");
                }
                self.at += 1;
                let node = self.expression()?;
                let var = match var {
                    Some(var) => {
                        self.fits(self.vars[var].ty, node)?;
                        var
                    }
                    None => self.new_var(&name, settled(self.ty(node)))?,
                };
                self.line_end()?;
                return self.put(var, node);
            }
            self.at -= 1;
        }
        let name = self.tokens[self.at].name();
        let ghost = self.ghosts.iter().position(|g| g.name == name && !g.params.is_empty());
        let known = self.vars.iter().any(|v| v.name == name) || self.global(&name).is_some();
        let place = if let Some(ghost) = ghost.filter(|_| !known && self.kind() == T::Name) {
            self.at += 1;
            self.call(ghost, true)?
        } else {
            self.place()?
        };
        let Node { kind, ty, a, b, calls, .. } = self.nodes[place];
        if self.kind() != T::Put {
            if kind != K::Call {
                return self.fail("this does nothing");
            }
            self.line_end()?;
            return self.write_call(place);
        }
        if kind != K::Load {
            return self.fail("nothing can be put in this");
        }
        self.at += 1;
        let node = self.expression()?;
        self.fits(ty, node)?;
        self.line_end()?;
        let from = self.operand(node, 1)?;
        if from == 1 && calls {
            emit!(self, "PUSH r1");
        }
        let t = if from == 1 { 2 } else { 1 };
        let (mut reg, mut off) = self.address(a as usize, t)?;
        if from == 1 && calls {
            emit!(self, "POP r1");
        }
        if reg < 0 {
            self.literal(t, off);
            (reg, off) = (t, 0);
        }
        emit!(self, "STORE{} r{reg}, {off}, r{from}", b * 8);
        Ok(())
    }

    fn drift(&mut self) -> Res<()> {
        let name = self.new_name()?;
        let mark = self.vars.len();
        let Token { line, file, .. } = self.tokens[self.at];
        let (top, next, out) = (self.new_label(), self.new_label(), self.new_label());
        if self.take("from") {
            let first = self.expression()?;
            if !self.take("until") {
                return self.fail("until should be here");
            }
            let mut end = self.expression()?;
            if secret(self.ty(first)) || secret(self.ty(end)) {
                return self.fail("a veiled value can't decide anything");
            }
            self.line_end()?;
            if self.nodes[end].kind != K::Num {
                let var = self.new_var("", NUMBER)?;
                self.put(var, end)?;
                end = self.variable(var);
            }
            let var = self.new_var(&name, NUMBER)?;
            self.put(var, first)?;
            self.mark(top);
            let now = self.variable(var);
            let more = self.both(K::Compare, now, end)?;
            self.nodes[more].op = "under";
            self.decide(more, 1, out, false)?;
            self.round(next, out)?;
            self.mark(next);
            let one = self.number(1);
            let step = self.pair("plus", now, one)?;
            self.put(var, step)?;
            self.jump("JMP", top);
            self.mark(out);
            self.fade(mark);
            return Ok(());
        }
        if !self.take("through") {
            return self.fail("through or from should be here");
        }
        let array = self.expression()?;
        let Node { ty, len, room, .. } = self.nodes[array];
        if many(ty) == 0 {
            return self.fail("this isn't an array");
        }
        let element = ty - MANY;
        let size = self.size(element);
        let at = self.new_var("", ty)?;
        self.put(at, array)?;
        let mut end = None;
        if self.take("until") {
            let count = self.expression()?;
            if secret(self.ty(count)) {
                return self.fail("a veiled value can't decide anything");
            }
            let var = self.new_var("", NUMBER)?;
            self.put(var, count)?;
            end = Some(var);
            if (len >= 0 || room >= 0) && !self.unguarded {
                let reg = {
                    let node = self.variable(var);
                    self.operand(node, 1)?
                };
                if len >= 0 {
                    emit!(self, "CMPI r{reg}, {len}");
                } else {
                    let most = self.node(K::Local, NUMBER, room, 0);
                    let most = self.operand(most, 2)?;
                    emit!(self, "CMP r{reg}, r{most}");
                }
                let fail = self.failure_at(line, file, "index");
                self.jump("JG", fail);
            }
        } else if len >= 0 || room >= 0 {
            let var = self.new_var("", NUMBER)?;
            let count = if len >= 0 { self.number(len) } else { self.variable(room as usize) };
            self.put(var, count)?;
            end = Some(var);
        } else if element != BYTE {
            return self.fail("until should say how many there are");
        }
        self.line_end()?;
        let now = self.variable(at);
        if let Some(var) = end {
            let count = self.variable(var);
            let size = self.number(size);
            let bytes = if self.nodes[size].a == 1 { count } else { self.pair("times", count, size)? };
            let start = self.node(K::Local, NUMBER, at as i64, 0);
            let sum = self.pair("plus", start, bytes)?;
            self.put(var, sum)?;
            self.mark(top);
            let more = self.both(K::Compare, now, count)?;
            self.nodes[more].op = "under";
            self.decide(more, 1, out, false)?;
        } else {
            self.mark(top);
        }
        let node = if many(element) > 0 || base(element) < SHAPE { self.load(now, element) } else { now };
        let var = self.new_var(&name, settled(element))?;
        self.put(var, node)?;
        if end.is_none() {
            let byte = self.variable(var);
            self.decide(byte, 1, out, false)?;
        }
        let size = self.number(size);
        let start = self.node(K::Local, NUMBER, at as i64, 0);
        let step = self.pair("plus", start, size)?;
        self.put(at, step)?;
        self.round(top, out)?;
        self.jump("JMP", top);
        self.mark(out);
        self.fade(mark);
        Ok(())
    }

    // ---- Functions ----

    fn function(&mut self, ghost: usize) -> Res<()> {
        self.at = self.ghosts[ghost].at;
        self.ret = self.ghosts[ghost].ret;
        let params = self.ghosts[ghost].params.clone();
        let (name, auto) = (self.ghosts[ghost].name.clone(), self.ghosts[ghost].auto);
        let kept = self.nodes.len();
        let before = std::mem::take(&mut self.out);
        (self.regs, self.regs_most, self.frame, self.depth) = (FIRST_REG, FIRST_REG, 0, 0);
        (self.veiled, self.unguarded) = (false, false);
        self.veils.clear();
        self.fails.clear();
        self.end_label = self.new_label();
        for (i, &ty) in params.iter().enumerate() {
            let param = self.new_name()?;
            let var = self.new_var(&param, settled(ty))?;
            emit!(self, "MOV r{}, r{}", self.vars[var].reg, i + 1);
            if auto && i == params.len() - 1 {
                self.vars[var].fixed = true;
                self.vars[var - 1].fixed = true;
                self.vars[var - 1].room = var as i64;
            }
            while !matches!(self.kind(), T::Comma | T::Back | T::Line) {
                self.at += 1;
            }
            self.skip(T::Comma);
        }
        while !self.skip(T::Line) {
            self.at += 1;
        }
        let main = name == "main";
        if main {
            emit!(self, "LEA r1, t.0");
            emit!(self, "LIT r2, {STRINGS}");
            emit!(self, "CALL veil_texts");
            for global in 0..self.globals.len() {
                let Global { address, init, .. } = self.globals[global];
                if let Some(node) = init
                    && !(self.nodes[node].kind == K::Num && self.nodes[node].a == 0)
                {
                    self.value(node, 1, 1)?;
                    emit!(self, "LIT r2, {address}");
                    emit!(self, "STORE64 r2, 0, r1");
                }
            }
        }
        self.block()?;
        self.fade(0);
        if !self.ended {
            emit!(self, "CLEAR r0");
        }
        let end = self.end_label;
        self.mark(end);
        for (off, size) in std::mem::take(&mut self.veils) {
            self.clear(off, size);
        }
        if main {
            for (address, size) in std::mem::take(&mut self.static_veils) {
                emit!(self, "LIT r1, {address}");
                emit!(self, "LIT r2, {size}");
                emit!(self, "CALL veil_clear");
            }
        }
        if self.veiled {
            for reg in 1..=LAST_TEMP {
                emit!(self, "CLEAR r{reg}");
            }
        }
        let frame = self.frame;
        if frame > 0 {
            emit!(self, "ADDI r{FRAME_REG}, r{FRAME_REG}, {frame}");
            emit!(self, "SETSP r{FRAME_REG}");
            emit!(self, "POP r{FRAME_REG}");
        }
        for reg in (FIRST_REG..self.regs_most).rev() {
            emit!(self, "POP r{reg}");
        }
        emit!(self, "RET");
        for (label, line, file, how) in std::mem::take(&mut self.fails) {
            self.mark(label);
            emit!(self, "LIT r1, {line}");
            let text = self.file_text(file)?;
            emit!(self, "LIT r2, {text}");
            emit!(self, "JMP veil_{how}");
        }
        let body = std::mem::replace(&mut self.out, before);
        let _ = writeln!(self.out, "\n{name}:");
        for reg in FIRST_REG..self.regs_most {
            emit!(self, "PUSH r{reg}");
        }
        if frame > 0 {
            emit!(self, "PUSH r{FRAME_REG}");
            emit!(self, "GETSP r{FRAME_REG}");
            emit!(self, "LIT r0, {frame}");
            emit!(self, "SUB r{FRAME_REG}, r{FRAME_REG}, r0");
            emit!(self, "SETSP r{FRAME_REG}");
        }
        self.out += &body;
        self.out += &std::mem::take(&mut self.tails);
        self.nodes.truncate(kept);
        Ok(())
    }

    /// The address of a file's name, without its directory, as a text.
    fn file_text(&mut self, file: usize) -> Res<i64> {
        self.file_texts.resize(self.files.len(), 0);
        if self.file_texts[file] == 0 {
            let name = self.files[file].rsplit('/').next().unwrap().to_string();
            self.file_texts[file] = self.text(name.as_bytes())?;
        }
        Ok(self.file_texts[file])
    }

    fn compile(&mut self, path: &str) -> Res<String> {
        (self.strings_end, self.statics_end) = (STRINGS, STATICS);
        self.read_file(Path::new(path))?;
        self.push(T::End, self.main_file, 1);
        self.outside()?;
        let Some(main) = self.ghosts.iter().position(|g| g.name == "main" && !g.beyond) else {
            return Err(format!("{path}: there is no ghost named main"));
        };
        if !self.ghosts[main].queued {
            return Err(format!("{path}: there is no ghost named main"));
        }
        self.out = "; Made from Veil. Do not edit.\n\n    .global main\n".into();
        self.inside = true;
        // After those that a variable outside names come all of the program's own.
        self.queue.extend((0..self.ghosts.len()).filter(|&g| self.ghosts[g].queued && !self.ghosts[g].beyond));
        self.queue.dedup();
        let mut done = 0;
        while done < self.queue.len() {
            self.function(self.queue[done])?;
            done += 1;
        }
        self.out += "\nt.0:\n";
        for text in &self.strings {
            let _ = writeln!(self.out, "    .string \"{}\"", shown(text));
        }
        self.out += "    .group 79\n\n    .extern veil_texts, veil_clear, veil_index, veil_divide\n";
        for ghost in &self.ghosts {
            if ghost.beyond && ghost.used {
                let _ = writeln!(self.out, "    .extern {}", ghost.name);
            }
        }
        Ok(std::mem::take(&mut self.out))
    }
}

/// Where WORD.veil is, for a file that summons it.
fn find(from: &Path, word: &str) -> Option<PathBuf> {
    let dir = from.parent().unwrap_or(Path::new(""));
    let name = format!("{word}.veil");
    [dir.join(&name), dir.join("../lib").join(&name), Path::new("userspace/lib").join(&name)]
        .into_iter()
        .find(|path| path.exists())
}

/// Text as the assembler wants it between quotes.
fn shown(text: &[u8]) -> String {
    let mut out = String::new();
    for &byte in text {
        match byte {
            b'"' | b'\\' => {
                out.push('\\');
                out.push(byte.into());
            }
            b' '..=b'~' => out.push(byte.into()),
            _ => {
                let _ = write!(out, "\\x{byte:02x}");
            }
        }
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [input, "-o", output] if input != output => Compiler::default()
            .compile(input)
            .and_then(|text| fs::write(output, text).map_err(|e| format!("{output}: {e}"))),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("invis-veil: {message}");
            ExitCode::FAILURE
        }
    }
}
