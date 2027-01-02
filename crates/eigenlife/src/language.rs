//! What each byte of a program does.
//!
//! The BFF family is data: a text file says which bytes stand for which
//! instruction (see `languages/README.md`). Forth and SUBLEQ work too differently
//! for that and have interpreters of their own.

use crate::bff::{Bff, Op};
use crate::forth::{Forth, Word};
use crate::rng::splitmix64;
use crate::trace::Tracer;
use crate::{forth, subleq, PROGRAM, TAPE};

/// The languages of the original code, under its names.
const BUILT_IN: [(&str, Source); 13] = [
    (
        "bff_noheads",
        Source::Text(include_str!("../languages/bff_noheads.txt")),
    ),
    (
        "bff_noheads_4bit",
        Source::Text(include_str!("../languages/bff_noheads_4bit.txt")),
    ),
    ("bff", Source::Text(include_str!("../languages/bff.txt"))),
    (
        "bff_perm",
        Source::Text(include_str!("../languages/bff_perm.txt")),
    ),
    ("bff8", Source::Text(include_str!("../languages/bff8.txt"))),
    (
        "bff8_noheads",
        Source::Text(include_str!("../languages/bff8_noheads.txt")),
    ),
    (
        "bff_selfmove",
        Source::Text(include_str!("../languages/bff_selfmove.txt")),
    ),
    ("forthtrivial", Source::Forth(forth::TRIVIAL)),
    ("forthtrivial_reset", Source::Forth(forth::TRIVIAL_RESET)),
    ("forthcopy", Source::Forth(forth::COPY)),
    ("forth", Source::Forth(forth::PLAIN)),
    ("rsubleq4", Source::Subleq { relative: true }),
    ("subleq", Source::Subleq { relative: false }),
];

enum Source {
    Text(&'static str),
    Forth(forth::Dialect),
    Subleq { relative: bool },
}

#[derive(Clone)]
pub struct Language {
    pub title: String,
    pub about: String,
    kind: Kind,
    /// The start of a program that copies itself, with room for data. Empty if nobody
    /// wrote one.
    replicator: Vec<Option<u8>>,
    /// Whether its end mirrors its start, for copies that come out backwards.
    mirrored: bool,
}

#[derive(Clone)]
enum Kind {
    Bff(Box<Bff>),
    Forth(Box<Forth>),
    Subleq { relative: bool },
}

/// What a byte is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Role {
    /// Does nothing by itself.
    Data,
    /// Data that ends loops.
    Zero,
    Copy,
    Jump,
    Move,
    Math,
    /// Where to read, write or jump. SUBLEQ has nothing else.
    Address,
}

impl Default for Language {
    /// The paper's language.
    fn default() -> Self {
        Self::named("bff_noheads").unwrap()
    }
}

impl Language {
    pub fn names() -> impl Iterator<Item = &'static str> {
        BUILT_IN.iter().map(|(name, _)| *name)
    }

    pub fn named(name: &str) -> Option<Self> {
        let (_, source) = BUILT_IN.iter().find(|(n, _)| *n == name)?;
        let plain = |code: &[i8]| code.iter().map(|&b| Some(b as u8)).collect();
        Some(match source {
            Source::Text(text) => Self::from_text(text).unwrap(),
            Source::Forth(dialect) => Language {
                title: dialect.title.into(),
                about: dialect.about.into(),
                kind: Kind::Forth(Box::new(Forth::new(dialect))),
                replicator: plain(dialect.replicator),
                mirrored: false,
            },
            Source::Subleq { relative } => Language {
                title: if *relative { "RSUBLEQ4" } else { "SUBLEQ" }.into(),
                about: "One instruction: subtract, then maybe jump. The paper never saw a replicator appear by itself.".into(),
                kind: Kind::Subleq { relative: *relative },
                replicator: if *relative {
                    plain(&subleq::RELATIVE_REPLICATOR)
                } else {
                    plain(&subleq::ABSOLUTE_REPLICATOR)
                },
                mirrored: false,
            },
        })
    }

    /// Read a language of the BFF family from a text file.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let (mut title, mut about) = (String::from("Custom"), String::new());
        let mut bff = Bff::new();
        let mut zeros = Vec::new();
        let mut replicator = None;
        for (i, line) in text.lines().enumerate() {
            let at = |e: String| format!("line {}: {e}", i + 1);
            let line = line.trim();
            let Some(word) = line
                .split_whitespace()
                .next()
                .filter(|w| !w.starts_with('#'))
            else {
                continue;
            };
            let rest = line[word.len()..].trim();
            match word {
                "title" => title = rest.into(),
                "about" => about = rest.into(),
                "heads" if rest == "tape" => bff.heads_on_tape = true,
                "zero" => zeros.extend(bytes(rest).map_err(at)?),
                "replicator" | "mirrored" => replicator = Some((i + 1, word, rest)),
                _ => {
                    let op = Op::ALL
                        .into_iter()
                        .find(|op| word.chars().eq([op.symbol()]));
                    let op = op.ok_or_else(|| at(format!("don't know what \"{line}\" means")))?;
                    bff.assign(op, &bytes(rest).map_err(at)?).map_err(at)?;
                }
            }
        }
        if zeros.is_empty() {
            zeros.push(0);
        }
        bff.finish(&zeros)?;
        let mut language = Language {
            title,
            about,
            kind: Kind::Bff(Box::new(bff)),
            replicator: Vec::new(),
            mirrored: false,
        };
        // Last, because it's written in the instructions.
        if let Some((line, word, code)) = replicator {
            language.replicator = language
                .read(code)
                .map_err(|e| format!("line {line}: {e}"))?;
            language.mirrored = word == "mirrored";
            if language.mirrored && language.replicator.len() > PROGRAM / 2 {
                return Err(format!("line {line}: only half of a mirrored program fits"));
            }
        }
        Ok(language)
    }

    /// Run two joined programs for at most `steps` steps. Returns how many
    /// instructions ran, not counting bytes that do nothing.
    #[inline]
    pub fn run(&self, tape: &mut [u8; TAPE], steps: u32) -> u32 {
        self.run_traced(tape, steps, &mut ())
    }

    /// The same, while watching which bytes move where.
    #[inline]
    pub fn run_traced<T: Tracer>(&self, tape: &mut [u8; TAPE], steps: u32, tracer: &mut T) -> u32 {
        match &self.kind {
            Kind::Bff(l) => l.run(tape, steps, tracer),
            Kind::Forth(l) => l.run(tape, steps, tracer),
            Kind::Subleq { relative: true } => subleq::relative(tape, steps, tracer),
            Kind::Subleq { relative: false } => subleq::absolute(tape, steps, tracer),
        }
    }

    pub fn role(&self, byte: u8) -> Role {
        match &self.kind {
            Kind::Bff(l) => match l.op(byte) {
                Some(Op::Copy01 | Op::Copy10 | Op::Copy10Step) => Role::Copy,
                Some(Op::Open | Op::Close | Op::Skip8 | Op::Back8) => Role::Jump,
                Some(Op::Dec0 | Op::Inc0 | Op::Dec1 | Op::Inc1) => Role::Move,
                Some(Op::Plus | Op::Minus) => Role::Math,
                None if l.is_zero(byte) => Role::Zero,
                None => Role::Data,
            },
            Kind::Forth(l) => match l.word(byte) {
                Word::Nop => Role::Data,
                Word::Jump | Word::If0 => Role::Jump,
                Word::Dup | Word::Drop | Word::Swap | Word::Const => Role::Move,
                Word::Inc | Word::Dec | Word::Add | Word::Sub | Word::Xor => Role::Math,
                _ => Role::Copy,
            },
            Kind::Subleq { .. } => Role::Address,
        }
    }

    /// A character for a byte that is an instruction.
    pub fn symbol(&self, byte: u8) -> Option<char> {
        match &self.kind {
            Kind::Bff(l) => l.op(byte).map(Op::symbol),
            Kind::Forth(l) => l.symbol(byte),
            Kind::Subleq { .. } => None,
        }
    }

    /// Turn text into a program. Numbers work in every language, such as `9 16 -3`.
    /// BFF also takes symbols, such as `[{.>]`, with `0` for a zero byte and `_` for
    /// one that does nothing.
    pub fn parse(&self, text: &str) -> Result<Vec<u8>, String> {
        let idle = self.idle().next().unwrap_or(0);
        Ok(self.read(text)?.iter().map(|b| b.unwrap_or(idle)).collect())
    }

    /// The same, with `None` where there is room for data.
    fn read(&self, text: &str) -> Result<Vec<Option<u8>>, String> {
        let symbol = |bff: &Bff, c| match c {
            '_' => Some(None),
            '0' => Some((0..=255).find(|&b| bff.is_zero(b))),
            _ => (0..=255).find(|&b| self.symbol(b) == Some(c)).map(Some),
        };
        let number = |word: &str| word.parse().ok().filter(|n| (-128..=255).contains(n));
        let mut program = Vec::new();
        for word in text.split_whitespace() {
            let symbols: Option<Vec<_>> = match &self.kind {
                // By itself, 0 is a number like any other.
                Kind::Bff(bff) if word != "0" => word.chars().map(|c| symbol(bff, c)).collect(),
                _ => None,
            };
            if let Some(symbols) = symbols {
                program.extend(symbols);
            } else if let Some(n) = number(word) {
                program.push(Some(n as i16 as u8));
            } else {
                let takes = if matches!(self.kind, Kind::Bff(_)) {
                    "symbols and numbers"
                } else {
                    "numbers"
                };
                return Err(format!(
                    "can't read \"{word}\": {} takes {takes} from -128 to 255",
                    self.title
                ));
            }
        }
        match program.len() {
            0..=PROGRAM => Ok(program),
            n => Err(format!(
                "a program has at most {PROGRAM} bytes, and this one has {n}"
            )),
        }
    }

    /// A program as numbers, which `parse` reads back exactly in any language.
    pub fn numbers(program: &[u8]) -> String {
        let words: Vec<String> = program.iter().map(|&b| (b as i8).to_string()).collect();
        words.join(" ")
    }

    /// A program to look at: one symbol per byte, with `0` for zeros and `_` for data.
    /// SUBLEQ has no symbols and shows numbers.
    pub fn text(&self, program: &[u8]) -> String {
        if let Kind::Subleq { .. } = self.kind {
            return Self::numbers(program);
        }
        let plain = |b| if self.role(b) == Role::Zero { '0' } else { '_' };
        let symbol = |&b: &u8| self.symbol(b).unwrap_or_else(|| plain(b));
        program.iter().map(symbol).collect()
    }

    /// A hand-written program that copies itself, if the language has one. `key` picks
    /// the data around its code.
    pub fn replicator(&self, key: u64) -> Option<[u8; PROGRAM]> {
        let idle: Vec<u8> = self.idle().collect();
        let data = |i: usize| match idle.len() as u64 {
            0 => 0,
            n => idle[(splitmix64(key.wrapping_add(i as u64)) % n) as usize],
        };
        let byte = |i: usize| {
            let i = if self.mirrored {
                i.min(PROGRAM - 1 - i)
            } else {
                i
            };
            self.replicator
                .get(i)
                .copied()
                .flatten()
                .unwrap_or_else(|| data(i))
        };
        (!self.replicator.is_empty()).then(|| std::array::from_fn(byte))
    }

    /// The bytes that can sit anywhere in a program and change nothing.
    fn idle(&self) -> impl Iterator<Item = u8> + '_ {
        let scrambles = |b| matches!(&self.kind, Kind::Forth(l) if l.scrambles(b));
        (0..=255).filter(move |&b| self.role(b) == Role::Data && !scrambles(b))
    }
}

/// `91`, `[`, `16-23` and `6/16`, separated by spaces.
fn bytes(text: &str) -> Result<Vec<u8>, String> {
    let number = |s: &str| {
        s.parse::<u8>()
            .map_err(|_| format!("\"{s}\" is not a byte (0 to 255)"))
    };
    let mut out = Vec::new();
    for part in text.split_whitespace() {
        let before = out.len();
        let character = part
            .parse::<char>()
            .ok()
            .filter(|c| c.is_ascii() && !c.is_ascii_digit());
        if let Some(c) = character {
            out.push(c as u8);
        } else if let Some((from, step)) = part.split_once('/') {
            if let (from, step @ 1..) = (number(from)?, number(step)?) {
                out.extend((from..=255).step_by(step as usize));
            }
        } else if let Some((from, to)) = part.split_once('-') {
            out.extend(number(from)?..=number(to)?);
        } else {
            out.push(number(part)?);
        }
        if out.len() == before {
            return Err(format!("\"{part}\" stands for no bytes at all"));
        }
    }
    if out.is_empty() {
        Err("no bytes given".into())
    } else {
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_way_to_write_bytes() {
        let l = Language::from_text("title T\n# note\n[ 91 200\n] ]\n. 10-12\n> 240/5\nzero 0 7\n")
            .unwrap();
        assert_eq!(l.title, "T");
        assert_eq!(
            (l.symbol(91), l.symbol(200), l.symbol(b']')),
            (Some('['), Some('['), Some(']'))
        );
        assert_eq!([10, 11, 12].map(|b| l.symbol(b)), [Some('.'); 3]);
        assert_eq!([240, 245, 250, 255].map(|b| l.symbol(b)), [Some('>'); 4]);
        assert_eq!(
            [0, 7, 8].map(|b| l.role(b)),
            [Role::Zero, Role::Zero, Role::Data]
        );
    }

    #[test]
    fn explains_mistakes() {
        let error = |text| Language::from_text(text).err().unwrap();
        assert_eq!(error("[ 91\n? 4"), "line 2: don't know what \"? 4\" means");
        assert_eq!(error("[ 300"), "line 1: \"300\" is not a byte (0 to 255)");
        assert_eq!(
            error("[ 91\n] 90 91"),
            "line 2: byte 91 already stands for \"[\""
        );
        assert_eq!(error("."), "line 1: no bytes given");
        assert_eq!(
            error("+ 5 20-10"),
            "line 1: \"20-10\" stands for no bytes at all"
        );
        assert_eq!(error("+ 6/0"), "line 1: \"6/0\" stands for no bytes at all");
        assert_eq!(
            error("title nothing"),
            "a language needs at least one instruction"
        );
    }

    #[test]
    fn programs_read_back() {
        let program: [u8; PROGRAM] = std::array::from_fn(|i| splitmix64(i as u64) as u8);
        for name in Language::names() {
            let l = Language::named(name).unwrap();
            assert_eq!(
                l.parse(&Language::numbers(&program)).unwrap(),
                program,
                "{name}"
            );
        }
    }

    #[test]
    fn bff_reads_symbols() {
        let l = Language::default();
        assert_eq!(l.parse("[0] 7 -1").unwrap(), [b'[', 0, b']', 7, 255]);
        assert_eq!(l.text(b"[a]\0"), "[_]0");
        assert_eq!(l.text(&l.parse("[_]0").unwrap()), "[_]0");
        assert!(
            l.parse("[a]").is_err() && l.parse("256").is_err() && l.parse(&"+".repeat(65)).is_err()
        );
        // What counts as a zero depends on the language.
        let dense = Language::named("bff_noheads_4bit").unwrap();
        assert_eq!(dense.text(&[16, 30, 26, 1]), "0{._");
        assert_eq!(
            Language::from_text("+ 1\nzero 7\nzero 9")
                .unwrap()
                .text(&[0, 7, 9]),
            "_00"
        );
        assert_eq!(
            Language::from_text("+ 1\nzero 7")
                .unwrap()
                .parse("+0 0")
                .unwrap(),
            [1, 7, 0]
        );
        // Forth's symbols leave out how far to jump, so they can't stand for a program.
        assert!(Language::named("forth").unwrap().parse("dd").is_err());
    }

    #[test]
    fn languages_bring_their_replicator() {
        let text = "> 1\n. 2\nreplicator 9 _ .>\n";
        let program = Language::from_text(text).unwrap().replicator(5).unwrap();
        assert_eq!([program[0], program[2], program[3]], [9, 2, 1]);
        assert!(
            program[1] > 2 && program[4..].iter().all(|b| *b > 2),
            "data does something"
        );

        let program = Language::from_text("> 1\nmirrored >")
            .unwrap()
            .replicator(5)
            .unwrap();
        assert!(program.iter().eq(program.iter().rev()) && program[0] == 1);

        let long = format!("> 1\nmirrored {}", ">".repeat(33));
        assert_eq!(
            Language::from_text(&long).err().unwrap(),
            "line 2: only half of a mirrored program fits"
        );

        // Every byte does something, so there is none to fill up with.
        assert!(Language::from_text("+ 0-255\nreplicator +")
            .unwrap()
            .replicator(0)
            .is_some());
        assert!(Language::from_text("+ 1").unwrap().replicator(0).is_none());
        assert_eq!(
            Language::from_text("+ 1\nreplicator [").err().unwrap(),
            "line 2: can't read \"[\": Custom takes symbols and numbers from -128 to 255"
        );
    }
}
