//! Forth: words that work on a stack. Half of all bytes are jumps and a quarter
//! push a number.

use crate::rng::splitmix64;
use crate::trace::Tracer;
use crate::{PROGRAM, TAPE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    /// Read or write a byte of the first program, or of the second.
    Read0,
    Read1,
    Write0,
    Write1,
    /// Read or write any byte of the tape.
    Read,
    Write,
    Dup,
    Drop,
    Swap,
    If0,
    Inc,
    Dec,
    Add,
    Sub,
    /// Copy a byte to the same place in the other program.
    Copy0,
    Copy1,
    /// Copy any byte anywhere.
    Copy,
    Xor,
    Const,
    Jump,
    Nop,
}
use Word::*;

pub struct Dialect {
    pub title: &'static str,
    pub about: &'static str,
    /// What the bytes from 0 up stand for.
    words: &'static [Word],
    pub replicator: &'static [i8],
    resets: bool,
}

/// The byte that fights back in [`TRIVIAL_RESET`].
const GUARD: u8 = 19;

/// A jump back by one byte more than what is added to this.
const GO_BACK: i8 = -64;

pub const PLAIN: Dialect = Dialect {
    title: "Forth, no copy",
    about: "Copying takes two words: read a byte, then write it.",
    words: &[
        Read0, Read1, Write0, Write1, Dup, Drop, Swap, If0, Inc, Dec, Add, Sub,
    ],
    // Repeat the top twice, read there, write across, add one, go back.
    replicator: &[4, 4, 0, 3, 8, GO_BACK + 4],
    resets: false,
};
pub const COPY: Dialect = Dialect {
    title: "Forth, free copy",
    about: "One word copies any byte to any place.",
    words: &[
        Read, Write, Copy, Xor, Dup, Drop, Swap, If0, Inc, Dec, Add, Sub,
    ],
    // Repeat the top twice, flip one to the other program, copy, add one, go back.
    replicator: &[4, 4, 3, 2, 8, GO_BACK + 4],
    resets: false,
};
pub const TRIVIAL: Dialect = Dialect {
    title: "Forth",
    about: "The paper's Forth. A single byte can copy itself, so life starts small and then grows.",
    words: &[
        Read0, Read1, Write0, Write1, Dup, Drop, Swap, If0, Inc, Dec, Add, Sub, Copy0, Copy1,
    ],
    // Add one, repeat it, copy that byte across, go back.
    replicator: &[8, 4, 12, GO_BACK + 2],
    resets: false,
};
pub const TRIVIAL_RESET: Dialect = Dialect {
    title: "Forth, with resets",
    about: "The paper's Forth, but overwriting byte 19 scrambles the program that did it.",
    resets: true,
    ..TRIVIAL
};

#[derive(Clone)]
pub struct Forth {
    words: [Word; 256],
    resets: bool,
}

impl Forth {
    pub fn new(dialect: &Dialect) -> Self {
        let words = std::array::from_fn(|b| match b {
            128.. => Jump,
            64.. => Const,
            _ => dialect.words.get(b).copied().unwrap_or(Nop),
        });
        Forth {
            words,
            resets: dialect.resets,
        }
    }

    pub fn word(&self, byte: u8) -> Word {
        self.words[byte as usize]
    }

    pub fn symbol(&self, byte: u8) -> Option<char> {
        Some(match self.word(byte) {
            Nop => return None,
            Jump if byte & 64 != 0 => '<',
            Jump => '>',
            Const => '#',
            Read0 | Read => 'r',
            Read1 => 'R',
            Write0 | Write => 'w',
            Write1 => 'W',
            Copy0 | Copy => 'c',
            Copy1 => 'C',
            Dup => 'd',
            Drop => 'x',
            Swap => 's',
            If0 => '?',
            Inc => '+',
            Dec => '-',
            Add => 'a',
            Sub => 'b',
            Xor => '^',
        })
    }

    pub fn run<T: Tracer>(&self, tape: &mut [u8; TAPE], budget: u32, tracer: &mut T) -> u32 {
        let mut stack = [0u8; 128];
        let mut depth = 0;
        let mut overflow = false;
        macro_rules! pop {
            () => {
                if depth == 0 {
                    0
                } else {
                    depth -= 1;
                    stack[depth]
                }
            };
        }
        macro_rules! push {
            ($value:expr) => {{
                let value = $value;
                if depth == stack.len() {
                    overflow = true;
                } else {
                    stack[depth] = value;
                    depth += 1;
                }
            }};
        }
        macro_rules! at {
            ($size:expr) => {
                pop!() as usize % $size
            };
        }
        let (mut pc, mut steps, mut idle) = (0i32, 0, 0);
        while steps < budget {
            let byte = tape[pc as usize];
            match self.word(byte) {
                Read0 => push!(tape[at!(PROGRAM)]),
                Read1 => push!(tape[PROGRAM + at!(PROGRAM)]),
                Read => push!(tape[at!(TAPE)]),
                word @ (Write0 | Write1 | Write) => {
                    let value = pop!();
                    let to = match word {
                        Write0 => at!(PROGRAM),
                        Write1 => PROGRAM + at!(PROGRAM),
                        _ => at!(TAPE),
                    };
                    if word == Write1 && self.scrambles(tape[to]) {
                        scramble(tape, pc, tracer);
                    } else {
                        tape[to] = value;
                        tracer.edit(to, value);
                    }
                }
                Copy0 => {
                    let from = at!(PROGRAM);
                    if self.scrambles(tape[PROGRAM + from]) {
                        scramble(tape, pc, tracer);
                    } else {
                        tape[PROGRAM + from] = tape[from];
                        tracer.copy(PROGRAM + from, from);
                    }
                }
                Copy1 => {
                    let to = at!(PROGRAM);
                    tape[to] = tape[PROGRAM + to];
                    tracer.copy(to, PROGRAM + to);
                }
                Copy => {
                    let to = at!(TAPE);
                    let from = at!(TAPE);
                    tape[to] = tape[from];
                    tracer.copy(to, from);
                }
                Dup => {
                    let value = pop!();
                    push!(value);
                    push!(value);
                }
                Drop => {
                    pop!();
                }
                Swap => {
                    let (a, b) = (pop!(), pop!());
                    push!(a);
                    push!(b);
                }
                If0 => {
                    let value = pop!();
                    pc += (value != 0) as i32;
                    push!(value);
                }
                Inc => push!(pop!().wrapping_add(1)),
                Dec => push!(pop!().wrapping_sub(1)),
                Add => {
                    let (a, b) = (pop!(), pop!());
                    push!(a.wrapping_add(b));
                }
                Sub => {
                    let (a, b) = (pop!(), pop!());
                    push!(a.wrapping_sub(b));
                }
                Xor => push!(pop!() ^ 64),
                Const => push!(byte & 63),
                Jump => {
                    let by = (byte & 63) as i32 + 1;
                    pc += if byte & 64 != 0 { -by } else { by } - 1;
                }
                Nop => idle += 1,
            }
            pc += 1;
            steps += 1;
            if !(0..TAPE as i32).contains(&pc) || overflow {
                break;
            }
        }
        steps - idle
    }

    /// Whether overwriting this byte across the tape scrambles the program.
    pub fn scrambles(&self, overwritten: u8) -> bool {
        self.resets && overwritten == GUARD
    }
}

/// Fill the first program with random bytes that depend on the whole tape.
fn scramble<T: Tracer>(tape: &mut [u8; TAPE], pc: i32, tracer: &mut T) {
    let key = tape.iter().fold(0, |key, &b| splitmix64(key ^ b as u64));
    let base = key
        .wrapping_mul((PROGRAM * PROGRAM) as u64)
        .wrapping_add(pc as u64 * PROGRAM as u64);
    for (i, byte) in tape[..PROGRAM].iter_mut().enumerate() {
        *byte = splitmix64(base.wrapping_add(i as u64)) as u8;
        tracer.edit(i, *byte);
    }
}
