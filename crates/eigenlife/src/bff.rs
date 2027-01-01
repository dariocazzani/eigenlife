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

#[derive(Clone)]
pub struct Bff {
    ops: [Option<Op>; 256],
    zeros: [bool; 256],
    pub heads_on_tape: bool,
}

impl Bff {
    pub fn new() -> Self {
        Bff {
            ops: [None; 256],
            zeros: [false; 256],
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

    /// Bytes that do nothing cost a step each.
    pub fn run<T: Tracer>(&self, tape: &mut [u8; TAPE], budget: u32, tracer: &mut T) -> u32 {
        const WRAP: usize = TAPE - 1;
        let (mut head0, mut head1, mut pc) = (0, 0, 0);
        if self.heads_on_tape {
            (head0, head1, pc) = (tape[0] as usize & WRAP, tape[1] as usize & WRAP, 2);
        }
        macro_rules! copy {
            ($to:expr, $from:expr) => {{
                tape[$to] = tape[$from];
                tracer.copy($to, $from);
            }};
        }
        let (mut steps, mut idle) = (0, 0);
        while steps < budget && pc < TAPE {
            steps += 1;
            let Some(op) = self.ops[tape[pc] as usize] else {
                idle += 1;
                pc += 1;
                continue;
            };
            match op {
                Op::Dec0 => head0 = head0.wrapping_sub(1) & WRAP,
                Op::Inc0 => head0 = (head0 + 1) & WRAP,
                Op::Dec1 => head1 = head1.wrapping_sub(1) & WRAP,
                Op::Inc1 => head1 = (head1 + 1) & WRAP,
                Op::Plus | Op::Minus => {
                    let by = if op == Op::Plus { 1 } else { 255 };
                    tape[head0] = tape[head0].wrapping_add(by);
                    tracer.edit(head0, tape[head0]);
                }
                Op::Copy01 => copy!(head1, head0),
                Op::Copy10 => copy!(head0, head1),
                Op::Copy10Step => {
                    copy!(head0, head1);
                    head1 = (head1 + 1) & WRAP;
                }
                Op::Open if self.is_zero(tape[head0]) => {
                    match self.partner(tape, pc + 1..TAPE, Op::Open, Op::Close) {
                        Some(at) => pc = at,
                        None => break,
                    }
                }
                Op::Close if !self.is_zero(tape[head0]) => {
                    match self.partner(tape, (0..pc).rev(), Op::Close, Op::Open) {
                        Some(at) => pc = at,
                        None => break,
                    }
                }
                Op::Skip8 if self.is_zero(tape[head0]) => pc += 8,
                Op::Back8 if !self.is_zero(tape[head0]) => match pc.checked_sub(8) {
                    Some(at) => pc = at,
                    None => break,
                },
                Op::Open | Op::Close | Op::Skip8 | Op::Back8 => {}
            }
            pc += 1;
        }
        steps - idle
    }

    /// The first bracket on `path` that pairs up with the one before it.
    fn partner(
        &self,
        tape: &[u8; TAPE],
        mut path: impl Iterator<Item = usize>,
        from: Op,
        to: Op,
    ) -> Option<usize> {
        let mut depth = 1;
        path.find(|&at| {
            let op = self.ops[tape[at] as usize];
            depth += (op == Some(from)) as i32 - (op == Some(to)) as i32;
            depth == 0
        })
    }
}
