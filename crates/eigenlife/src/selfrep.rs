//! Does a program copy itself? The original's `CheckSelfRep`.
//!
//! The program runs against several random partners, for several generations each.
//! The score counts the bytes that keep coming back in both halves of the tape.

use rayon::prelude::*;

use crate::rng::{seed_fn, splitmix64};
use crate::{Config, Language, Soup, PROGRAM, TAPE};

const PARTNERS: usize = 13;
const GENERATIONS: usize = 5;
/// The original calls a program a replicator from this score up, out of 64.
pub const REPLICATES: u32 = 5;

impl Soup {
    /// The programs that copy themselves and their scores, as the original counts them.
    pub fn replicators(&self) -> Vec<(usize, u32)> {
        let Config {
            language,
            seed,
            steps,
            ..
        } = &self.config;
        // The original draws the partners from the last epoch it ran.
        let seed = seed_fn(*seed, self.epoch.saturating_sub(1));
        let first = (self.programs() as u64).wrapping_mul(seed);
        let score = |(i, p)| (i, score(language, p, first.wrapping_add(i as u64), *steps));
        let programs = self.bytes.par_chunks(PROGRAM).enumerate();
        programs
            .map(score)
            .filter(|(_, score)| *score >= REPLICATES)
            .collect()
    }
}

/// Score a program. `key` picks its random partners.
pub fn score(language: &Language, program: &[u8], key: u64, steps: u32) -> u32 {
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
                language.run(&mut tape, steps, &mut ());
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
