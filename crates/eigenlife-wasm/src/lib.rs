//! One universe, for the web page's worker to drive.

use std::collections::HashMap;

use wasm_bindgen::prelude::*;

use eigenlife::lang::{OPS, PROG_LEN, STEP_BUDGET};
use eigenlife::rng::{seed_fn, splitmix64};
use eigenlife::soup::{mutation_prob_from_f64, Config, Soup};
use eigenlife::spatial::{SpatialConfig, SpatialSoup};
use eigenlife::{check_self_rep, metrics, K_SELFREP_THRESHOLD};

/// How many copies `plant` scatters. One alone is usually overwritten before it
/// gets going.
const PLANTED: u64 = 16;

/// Programs with less code than this say nothing about ancestry: there are so few
/// of them that strangers look alike. The shortest copier needs this much.
const LEAST_CODE: usize = 4;

enum World {
    Mixed(Soup),
    Grid(SpatialSoup),
}

#[wasm_bindgen]
pub struct Universe {
    world: World,
    seed: u64,
    epoch: u64,
}

#[wasm_bindgen]
impl Universe {
    /// Every program can meet every other. `programs` must be even.
    pub fn mixed(programs: usize, seed: u32, mutation: f64) -> Universe {
        let soup = Soup::new(Config {
            num_programs: programs,
            seed: seed as u64,
            mutation_prob: mutation_prob_from_f64(mutation),
            ..Config::default()
        });
        Universe { world: World::Mixed(soup), seed: seed as u64, epoch: 0 }
    }

    /// Programs only meet their neighbours.
    pub fn grid(width: usize, height: usize, seed: u32, mutation: f64) -> Universe {
        let soup = SpatialSoup::new(SpatialConfig {
            width,
            height,
            seed: seed as u64,
            mutation_prob: mutation_prob_from_f64(mutation),
            step_budget: STEP_BUDGET,
            trace: false,
            radius: 2,
        });
        Universe { world: World::Grid(soup), seed: seed as u64, epoch: 0 }
    }

    pub fn step(&mut self) {
        match &mut self.world {
            World::Mixed(s) => s.epoch(self.epoch),
            World::Grid(s) => s.epoch(self.epoch),
        };
        self.epoch += 1;
    }

    /// Scatter copies of a hand-written replicator. The seed and the epoch decide
    /// where, so a link can repeat it.
    pub fn plant(&mut self) {
        let key = seed_fn(self.seed, self.epoch ^ u64::MAX);
        let program = replicator(key);
        let soup = match &mut self.world {
            World::Mixed(s) => &mut s.soup,
            World::Grid(s) => &mut s.soup,
        };
        let programs = (soup.len() / PROG_LEN) as u64;
        for k in 0..PLANTED {
            let at = (splitmix64(key ^ (1000 + k)) % programs) as usize * PROG_LEN;
            soup[at..at + PROG_LEN].copy_from_slice(&program);
        }
    }

    /// All programs, 64 bytes each.
    pub fn soup(&self) -> Vec<u8> {
        self.bytes().to_vec()
    }

    /// The paper's complexity. From 1 up, the soup counts as alive.
    pub fn complexity(&self) -> f64 {
        metrics::compute(self.bytes(), None, self.epoch, 0).higher_entropy
    }

    /// One byte per program: 0 if no other runs the same code, otherwise a number
    /// that depends only on that code. Four more bytes follow: the position of a
    /// program from the largest lineage, little-endian.
    pub fn lineages(&self) -> Vec<u8> {
        let codes: Vec<Option<u64>> = self
            .bytes()
            .chunks_exact(PROG_LEN)
            .map(|p| (p.iter().filter(|b| OPS.contains(b)).count() >= LEAST_CODE).then(|| code(p)))
            .collect();
        let mut lineages: HashMap<u64, (u32, u32)> = HashMap::new();
        for (i, code) in codes.iter().enumerate() {
            if let Some(code) = code {
                lineages.entry(*code).or_insert((0, i as u32)).0 += 1;
            }
        }
        let mut out: Vec<u8> = codes
            .iter()
            .map(|c| c.filter(|c| lineages[c].0 > 1).map_or(0, |c| 1 + (c % 255) as u8))
            .collect();
        // On a tie, the first in the soup, so the answer doesn't flicker.
        let top = lineages.values().max_by_key(|l| (l.0, u32::MAX - l.1)).map_or(0, |l| l.1);
        out.extend(top.to_le_bytes());
        out
    }

    /// How many programs run the same code as this one, itself included.
    pub fn copies(&self, index: usize) -> usize {
        let own = code(self.program(index));
        self.bytes().chunks_exact(PROG_LEN).filter(|p| code(p) == own).count()
    }

    /// Does this program copy itself onto random partners?
    pub fn replicates(&self, index: usize) -> bool {
        check_self_rep(self.program(index), 0, 1, self.seed) >= K_SELFREP_THRESHOLD
    }
}

impl Universe {
    fn bytes(&self) -> &[u8] {
        match &self.world {
            World::Mixed(s) => &s.soup,
            World::Grid(s) => &s.soup,
        }
    }

    fn program(&self, index: usize) -> &[u8] {
        &self.bytes()[index * PROG_LEN..][..PROG_LEN]
    }
}

/// `[{.>]`, data, `]>.{[`. It reads the same in both directions, because each copy
/// comes out mirrored. The data must avoid 0, which would stop the loop.
fn replicator(key: u64) -> [u8; PROG_LEN] {
    let mut program = [0; PROG_LEN];
    let mut data = (0..).map(|i| splitmix64(key.wrapping_add(i)) as u8).filter(|b| *b != 0 && !OPS.contains(b));
    for i in 0..PROG_LEN / 2 {
        let byte = b"[{.>]".get(i).copied().unwrap_or_else(|| data.next().unwrap());
        program[i] = byte;
        program[PROG_LEN - 1 - i] = byte;
    }
    program
}

/// A fingerprint of what a program does: its instructions, where they sit, and the
/// zeros, which end loops. All other data counts as the same.
fn code(program: &[u8]) -> u64 {
    program.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        let b = if b == 0 || OPS.contains(&b) { b } else { 1 };
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn takes_over(mut u: Universe) {
        for _ in 0..8 {
            u.step();
        }
        assert!(u.complexity() < metrics::ALIVE);
        u.plant();
        for _ in 0..96 {
            u.step();
        }
        let lineages = u.lineages();
        let top = u32::from_le_bytes(lineages[lineages.len() - 4..].try_into().unwrap()) as usize;
        assert!(u.complexity() >= metrics::ALIVE, "complexity {}", u.complexity());
        assert!(u.replicates(top));
        assert!(u.copies(top) > 500, "{} copies", u.copies(top));
    }

    #[test]
    fn planted_replicators_take_over_a_mixed_soup() {
        takes_over(Universe::mixed(2048, 7, 1.0 / 4096.0));
    }

    #[test]
    fn planted_replicators_take_over_a_grid() {
        takes_over(Universe::grid(64, 32, 7, 1.0 / 4096.0));
    }
}
