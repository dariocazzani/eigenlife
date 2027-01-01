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
/// One address byte points at the source and two at the target. A target can't be set
/// at once, only subtracted from, so every round subtracts the difference. The write
/// pointer counts up from -64, which is the same address as 64, but as a negative
/// number it always jumps: moving it on also closes the loop. The read pointer starts
/// at 64, and turns negative after 127. That ends the run.
#[rustfmt::skip]
pub const ABSOLUTE_REPLICATOR: [i8; 43] = [
    16, 16, 3, // source = 0
    19, 19, 6, 19, 8, -64, // read pointer = 64; it never jumps here, so -64 can sit here
    24, 24, 12, 24, 19, 15, // write pointer = -64
    38, 0, 18, // a = -source
    42, 64, 21, // b = -target
    38, 42, 24, // a = target - source
    -64, 38, 27, // target -= a
    38, 38, 30, 42, 42, 33, // a = b = 0
    19, 35, -1, // move on, or jump off the tape, which ends the run
    16, 35, 0, // move on; the last byte is a
    24, 35, 15, // move on and go around
    0, // b
];
