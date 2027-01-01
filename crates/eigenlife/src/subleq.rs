//! SUBLEQ: one instruction, subtract and jump if the result is zero or negative.

use crate::trace::Tracer;
use crate::TAPE;

/// Three bytes: `*a -= *b`, then maybe go to `c`.
pub fn absolute<T: Tracer>(tape: &mut [u8; TAPE], budget: u32, tracer: &mut T) -> u32 {
    let mut pc = 0;
    for step in 1..=budget {
        let [a, b] = [0, 1].map(|i| tape[pc + i] as usize % TAPE);
        tape[a] = tape[a].wrapping_sub(tape[b]);
        tracer.edit(a, tape[a]);
        pc = if tape[a] as i8 <= 0 {
            tape[pc + 2] as usize
        } else {
            pc + 3
        };
        if pc + 3 > TAPE {
            return step;
        }
    }
    budget
}

/// RSUBLEQ4, four bytes: `*a = *b - *c`, then maybe jump by `d`. Everything counts
/// from the instruction itself, which makes replicators shorter.
pub fn relative<T: Tracer>(tape: &mut [u8; TAPE], budget: u32, tracer: &mut T) -> u32 {
    let mut pc = 0i32;
    for step in 1..=budget {
        let here = pc as usize;
        let [a, b, c] = [0, 1, 2].map(|i| (here + tape[here + i] as usize) % TAPE);
        tape[a] = tape[b].wrapping_sub(tape[c]);
        tracer.edit(a, tape[a]);
        pc += if tape[a] as i8 <= 0 {
            tape[here + 3] as i8 as i32
        } else {
            4
        };
        if pc < 0 || pc + 4 > TAPE as i32 {
            return step;
        }
    }
    budget
}

/// A program that copies itself, from section 3.2 of the paper.
pub const RELATIVE_REPLICATOR: [i8; 25] = [
    9, 16, 20, 4, 4, 5, 19, 4, 0, 0, 12, 4, -3, -3, 9, 4, -8, 8, -7, -12, 0, -1, -1, -64, -73,
];

/// The same for plain SUBLEQ. The paper mentions one of 60 bytes, but doesn't show it.
///
/// One address byte points at the source and three at the target. Every round clears
/// the target, brings the source over by way of a spare byte, and moves all four
/// on. At the end the target's address reads as negative, which ends the run.
#[rustfmt::skip]
pub const ABSOLUTE_REPLICATOR: [i8; 45] = [
    25, 25, 3, // source = 0
    21, 21, 6, 21, 38, 9, // the three targets = 64
    22, 22, 12, 22, 38, 15, //
    27, 27, 18, 27, 38, 21, //
    64, 64, 24, // clear the target
    35, 0, 27, // spare = -source
    64, 35, 30, // target -= spare
    21, 41, 126, // move on, or stop
    22, 41, 0, // these three never jump, so their last bytes are free to hold
    27, 41, -64, // the spare, the -64 that sets the targets
    25, 41, -1, // and the -1 that moves things on
    35, 35, 21, // clear the spare and go around
];
