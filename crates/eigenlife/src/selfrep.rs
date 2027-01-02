//! Does a program copy itself? The original's `CheckSelfRep`.
//!
//! The program runs against several random partners, for several generations each.
//! The score counts the bytes that keep coming back in both halves of the tape.

use rayon::prelude::*;

use crate::rng::{seed_fn, splitmix64};
use crate::{Soup, PROGRAM, TAPE};

const PARTNERS: usize = 13;
const GENERATIONS: usize = 5;
/// The original calls a program a replicator from this score up, out of 64. In a
/// language that copies single bytes easily, random programs reach it too, so ask for
/// more there.
pub const REPLICATES: u32 = 5;

impl Soup {
    /// The places and scores of the programs that copy themselves, as the original counts
    /// them: those that score [`REPLICATES`] or more. `run` can be any function that runs
    /// a tape, such as `|tape| language.run(tape, 8192)`.
    pub fn replicators(&self, run: impl Fn(&mut [u8; TAPE]) -> u32 + Sync) -> Vec<(usize, u32)> {
        // The original draws the partners from the last epoch it ran.
        let seed = seed_fn(self.config.seed, self.epoch.saturating_sub(1));
        let first = (self.programs.len() as u64).wrapping_mul(seed);
        let score = |(i, p)| (i, score(p, first.wrapping_add(i as u64), &run));
        let programs = self.programs.par_iter().enumerate();
        programs
            .map(score)
            .filter(|(_, score)| *score >= REPLICATES)
            .collect()
    }
}

/// Score a program. `key` picks its random partners.
pub fn score(program: &[u8; PROGRAM], key: u64, run: impl Fn(&mut [u8; TAPE]) -> u32) -> u32 {
    let key = splitmix64(key);
    let tapes: Vec<[u8; TAPE]> = (1..=PARTNERS)
        .map(|partner| {
            let noise: [u8; PROGRAM] = std::array::from_fn(|i| {
                splitmix64(key ^ splitmix64((partner * PROGRAM + i) as u64)) as u8
            });
            let mut tape = [0; TAPE];
            tape[PROGRAM..].copy_from_slice(program);
            for _ in 0..GENERATIONS {
                tape.copy_within(PROGRAM.., 0);
                tape[PROGRAM..].copy_from_slice(&noise);
                run(&mut tape);
            }
            tape
        })
        .collect();
    let keeps = |i: usize| {
        (0..PARTNERS).any(|a| {
            let byte = tapes[a][i];
            let agree = tapes[a..].iter().filter(|t| t[i] == byte).count();
            agree > PARTNERS / 4 && (i >= PROGRAM || byte == program[i])
        })
    };
    let count = |half: usize| (0..PROGRAM).filter(|i| keeps(half * PROGRAM + i)).count() as u32;
    count(0).min(count(1))
}
