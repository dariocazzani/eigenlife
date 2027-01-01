//! The BFF family: two heads, a few instructions, and brackets that loop.
//! Instructions and data share one tape, so programs can rewrite themselves.

use crate::trace::Tracer;
use crate::TAPE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Open,
    Close,
    Plus,
    Minus,
    Copy01,
    Copy10,
    Dec0,
    Inc0,
    Dec1,
    Inc1,
    Skip8,
    Back8,
    Copy10Step,
}

impl Op {
    pub const ALL: [Op; 13] = [
        Op::Open,
        Op::Close,
        Op::Plus,
        Op::Minus,
        Op::Copy01,
        Op::Copy10,
        Op::Dec0,
        Op::Inc0,
        Op::Dec1,
        Op::Inc1,
        Op::Skip8,
        Op::Back8,
        Op::Copy10Step,
    ];

    pub fn symbol(self) -> char {
        b"[]+-.,<>{}();"[self as usize] as char
    }
}

const LIVE: u8 = 1;
const OPEN: u8 = 2;
const CLOSE: u8 = 4;

#[derive(Clone)]
pub struct Bff {
    ops: [Option<Op>; 256],
    zeros: [bool; 256],
    /// `LIVE`, `OPEN` and `CLOSE` for each byte.
    marks: [u8; 256],
    pub heads_on_tape: bool,
}

impl Bff {
    pub fn new() -> Self {
        Bff {
            ops: [None; 256],
            zeros: [false; 256],
            marks: [0; 256],
            heads_on_tape: false,
        }
    }

    pub fn assign(&mut self, op: Op, bytes: &[u8]) -> Result<(), String> {
        for &b in bytes {
            if let Some(other) = self.ops[b as usize].filter(|o| *o != op) {
                return Err(format!(
                    "byte {b} already stands for \"{}\"",
                    other.symbol()
                ));
            }
            self.ops[b as usize] = Some(op);
            self.marks[b as usize] = match op {
                Op::Open => LIVE | OPEN,
                Op::Close => LIVE | CLOSE,
                _ => LIVE,
            };
        }
        Ok(())
    }

    pub fn finish(&mut self, zeros: &[u8]) -> Result<(), String> {
        zeros.iter().for_each(|&b| self.zeros[b as usize] = true);
        if self.ops.iter().all(Option::is_none) {
            return Err("a language needs at least one instruction".into());
        }
        Ok(())
    }

    pub fn op(&self, byte: u8) -> Option<Op> {
        self.ops[byte as usize]
    }

    pub fn is_zero(&self, byte: u8) -> bool {
        self.zeros[byte as usize]
    }

    /// Bytes that do nothing cost a step each, but are skipped in one go: three
    /// bitmaps of the tape say where the instructions and brackets are.
    pub fn run<T: Tracer>(&self, tape: &mut [u8; TAPE], budget: u32, tracer: &mut T) -> u32 {
        let (mut live, mut open, mut close) = (0u128, 0u128, 0u128);
        for (i, &b) in tape.iter().enumerate() {
            let m = self.marks[b as usize] as u128;
            live |= (m & 1) << i;
            open |= (m >> 1 & 1) << i;
            close |= (m >> 2) << i;
        }
        const WRAP: usize = TAPE - 1;
        let (mut head0, mut head1, mut pc) = (0, 0, 0);
        if self.heads_on_tape {
            (head0, head1, pc) = (tape[0] as usize & WRAP, tape[1] as usize & WRAP, 2);
        }
        macro_rules! write {
            ($at:expr, $value:expr) => {{
                let (at, value): (usize, u8) = ($at, $value);
                let (old, new) = (self.marks[tape[at] as usize], self.marks[value as usize]);
                tape[at] = value;
                if old | new != 0 {
                    let (bit, m) = (1u128 << at, new as u128);
                    live = live & !bit | (m & 1) << at;
                    open = open & !bit | (m >> 1 & 1) << at;
                    close = close & !bit | (m >> 2) << at;
                }
            }};
        }
        macro_rules! copy {
            ($to:expr, $from:expr) => {{
                write!($to, tape[$from]);
                tracer.copy($to, $from);
            }};
        }
        let (mut steps, mut ran) = (0, 0);
        while steps < budget {
            let ahead = live >> pc;
            if ahead == 0 {
                break; // nothing but data up to the end
            }
            let idle = ahead.trailing_zeros();
            if idle >= budget - steps {
                break;
            }
            steps += idle + 1;
            ran += 1;
            pc += idle as usize;
            let Some(op) = self.ops[tape[pc] as usize] else {
                unreachable!()
            };
            match op {
                Op::Dec0 => head0 = head0.wrapping_sub(1) & WRAP,
                Op::Inc0 => head0 = (head0 + 1) & WRAP,
                Op::Dec1 => head1 = head1.wrapping_sub(1) & WRAP,
                Op::Inc1 => head1 = (head1 + 1) & WRAP,
                Op::Plus | Op::Minus => {
                    let by = if op == Op::Plus { 1 } else { 255 };
                    write!(head0, tape[head0].wrapping_add(by));
                    tracer.edit(head0, tape[head0]);
                }
                Op::Copy01 => copy!(head1, head0),
                Op::Copy10 => copy!(head0, head1),
                Op::Copy10Step => {
                    copy!(head0, head1);
                    head1 = (head1 + 1) & WRAP;
                }
                Op::Open if self.is_zero(tape[head0]) => match partner_ahead(open, close, pc) {
                    Some(at) => pc = at,
                    None => break,
                },
                Op::Close if !self.is_zero(tape[head0]) => match partner_behind(open, close, pc) {
                    Some(at) => pc = at,
                    None => break,
                },
                Op::Skip8 if self.is_zero(tape[head0]) => pc += 8,
                Op::Back8 if !self.is_zero(tape[head0]) => match pc.checked_sub(8) {
                    Some(at) => pc = at,
                    None => break,
                },
                Op::Open | Op::Close | Op::Skip8 | Op::Back8 => {}
            }
            pc += 1;
            if pc >= TAPE {
                break;
            }
        }
        ran
    }
}

/// The `]` that closes the `[` at `pc`.
fn partner_ahead(open: u128, close: u128, pc: usize) -> Option<usize> {
    let mut brackets = if pc + 1 < TAPE {
        (open | close) & (!0 << (pc + 1))
    } else {
        0
    };
    let mut depth = 1;
    while brackets != 0 {
        let at = brackets.trailing_zeros() as usize;
        depth = if close >> at & 1 == 1 {
            depth - 1
        } else {
            depth + 1
        };
        if depth == 0 {
            return Some(at);
        }
        brackets &= brackets - 1;
    }
    None
}

/// The `[` that opens the `]` at `pc`.
fn partner_behind(open: u128, close: u128, pc: usize) -> Option<usize> {
    let mut brackets = (open | close) & ((1 << pc) - 1);
    let mut depth = 1;
    while brackets != 0 {
        let at = TAPE - 1 - brackets.leading_zeros() as usize;
        depth = if open >> at & 1 == 1 {
            depth - 1
        } else {
            depth + 1
        };
        if depth == 0 {
            return Some(at);
        }
        brackets &= !(1 << at);
    }
    None
}
