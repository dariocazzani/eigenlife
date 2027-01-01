//! One universe, for the web page's worker to drive.

use std::cmp::Reverse;
use std::collections::HashMap;

use wasm_bindgen::prelude::*;

use eigenlife::rng::{seed_fn, splitmix64};
use eigenlife::{selfrep, Config, Language, Soup, World, PROGRAM};

/// How many copies `plant` scatters. One alone is usually overwritten before it
/// gets going.
const PLANTED: u64 = 16;

/// Programs are family if they have this many bytes in a row in common. Strangers
/// don't do that by chance.
const PIECE: usize = 8;

/// How often a piece has to appear to get a color.
const FAMILY: u32 = 16;

#[wasm_bindgen]
pub struct Universe(Soup);

/// The built-in languages, one per line: name, title and what it is, separated by
/// tabs.
#[wasm_bindgen]
pub fn languages() -> String {
    let line = |name| {
        let l = Language::named(name).unwrap();
        format!("{name}\t{}\t{}", l.title, l.about)
    };
    Language::names().map(line).collect::<Vec<_>>().join("\n")
}

/// Two bytes for each of the 256: its role (see `eigenlife::Role`) and its symbol,
/// or 0 if it is no instruction.
#[wasm_bindgen]
pub fn alphabet(language: &str) -> Vec<u8> {
    let l = named(language);
    (0..=255)
        .flat_map(|b| [l.role(b) as u8, l.symbol(b).map_or(0, |c| c as u8)])
        .collect()
}

fn named(language: &str) -> Language {
    Language::named(language).unwrap_or_default()
}

#[wasm_bindgen]
impl Universe {
    /// With a height of 0, any two of `width` programs can meet.
    #[wasm_bindgen(constructor)]
    pub fn new(language: &str, width: usize, height: usize, seed: u32, mutation: f64) -> Universe {
        let world = if height == 0 {
            World::Mixed { programs: width }
        } else {
            World::Grid { width, height }
        };
        let language = named(language);
        Universe(Soup::new(Config {
            world,
            language,
            seed: seed as u64,
            mutation,
            ..Config::default()
        }))
    }

    pub fn step(&mut self) {
        self.0.step();
    }

    /// Scatter copies of a hand-written replicator. The seed and the epoch decide
    /// where, so a link can repeat it.
    pub fn plant(&mut self) {
        let key = seed_fn(self.0.config.seed, self.0.epoch ^ u64::MAX);
        let program = self.0.config.language.replicator(key).unwrap();
        for k in 0..PLANTED {
            let at = (splitmix64(key ^ (1000 + k)) % self.0.programs() as u64) as usize * PROGRAM;
            self.0.bytes[at..at + PROGRAM].copy_from_slice(&program);
        }
    }

    /// All programs, 64 bytes each.
    pub fn soup(&self) -> Vec<u8> {
        self.0.bytes.clone()
    }

    /// The paper's complexity. From 1 up, the soup counts as alive.
    pub fn complexity(&self) -> f64 {
        self.0.measure().complexity
    }

    /// One byte per program: a color for the branch of a family it belongs to, or 0
    /// if it has none. Four more bytes follow: the position of the most typical
    /// program, little-endian.
    pub fn families(&self) -> Vec<u8> {
        // Once per program and direction, so repeating a piece earns nothing. A quarter
        // of all pieces tells families apart just as well, and sooner.
        let pieces = |program| {
            let sampled = |piece: &u64| number(*piece).is_multiple_of(4);
            let mut own: Vec<u64> = varied(program).filter(sampled).collect();
            own.sort_unstable();
            own.dedup();
            own.into_iter().map(number)
        };
        let mut spread: HashMap<u64, u32> = HashMap::new();
        for program in self.programs() {
            pieces(program).for_each(|piece| *spread.entry(piece).or_default() += 1);
        }
        // Next to a large family, small ones are noise.
        let least = spread
            .values()
            .max()
            .map_or(FAMILY, |most| FAMILY.max(most / 64));

        let (mut out, mut ranking) = (Vec::new(), Vec::new());
        for (i, program) in self.programs().enumerate() {
            let (mut branch, mut shared) = (None, 0);
            for piece in pieces(program) {
                let count = spread[&piece];
                shared += count as u64;
                if count >= least {
                    // Any fixed order will do: it makes relatives pick the same piece.
                    branch = Some(branch.map_or(piece, |b: u64| b.min(piece)));
                }
            }
            out.push(branch.map_or(0, |piece| 1 + (piece % 255) as u8));
            ranking.push((Reverse(shared), i));
        }
        // Typical is having the most in common with the rest. Those at the top differ
        // in details that can break them, so take the first that works.
        ranking.sort_unstable();
        let mut top = ranking.iter().map(|(_, i)| *i);
        let typical = top
            .clone()
            .take(16)
            .find(|i| self.replicates(*i))
            .or(top.next());
        out.extend((typical.unwrap_or(0) as u32).to_le_bytes());
        out
    }

    /// How many other programs have a piece in common with this one.
    pub fn relatives(&self, index: usize) -> usize {
        let mut own: Vec<u64> = varied(self.program(index)).map(number).collect();
        own.sort_unstable();
        let related = |p: &&[u8]| {
            p.windows(PIECE)
                .any(|piece| own.binary_search(&number(bytes(piece))).is_ok())
        };
        self.programs().filter(related).count().saturating_sub(1)
    }

    /// Does this program copy itself onto random partners?
    pub fn replicates(&self, index: usize) -> bool {
        let Config {
            language,
            seed,
            steps,
            ..
        } = &self.0.config;
        selfrep::score(language, self.program(index), *seed, *steps) >= selfrep::REPLICATES
    }
}

impl Universe {
    fn programs(&self) -> impl Iterator<Item = &[u8]> {
        self.0.bytes.chunks(PROGRAM)
    }

    fn program(&self, index: usize) -> &[u8] {
        &self.0.bytes[index * PROGRAM..][..PROGRAM]
    }
}

/// The pieces of a program, without those that say nothing about ancestry, such as
/// runs of zeros.
fn varied(program: &[u8]) -> impl Iterator<Item = u64> + '_ {
    let distinct = |piece: &[u8]| {
        (0..PIECE)
            .filter(|&i| !piece[..i].contains(&piece[i]))
            .count()
    };
    program
        .windows(PIECE)
        .filter(move |piece| distinct(piece) >= 4)
        .map(bytes)
}

fn bytes(piece: &[u8]) -> u64 {
    u64::from_le_bytes(piece.try_into().unwrap())
}

/// A number for a piece. Its mirror image gets the same one, because many
/// replicators copy backwards.
fn number(piece: u64) -> u64 {
    splitmix64(piece.min(piece.swap_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn takes_over(language: &str, width: usize, height: usize) {
        let mut u = Universe::new(language, width, height, 7, 1.0 / 4096.0);
        u.step();
        assert!(u.complexity() < eigenlife::ALIVE);
        u.plant();
        for _ in 0..128 {
            u.step();
        }
        assert!(
            u.complexity() >= eigenlife::ALIVE,
            "{language}: complexity {}",
            u.complexity()
        );

        let families = u.families();
        let (colors, typical) = families.split_at(families.len() - 4);
        let typical = u32::from_le_bytes(typical.try_into().unwrap()) as usize;
        assert!(u.replicates(typical), "{language}");
        assert!(
            u.relatives(typical) > u.0.programs() / 4,
            "{language}: {} relatives",
            u.relatives(typical)
        );
        assert!(
            colors.iter().filter(|c| **c > 0).count() > u.0.programs() / 2,
            "{language}"
        );
    }

    /// A fingerprint of planted soups in every language. The browser has to agree,
    /// which `scripts/check-web.mjs` checks.
    const GROWN: u64 = 0x1abc_40ac_ec91_51c5;

    #[test]
    fn grows_the_same_everywhere() {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        for name in Language::names() {
            let mut u = Universe::new(name, 64, 32, 3, 0.001);
            for epoch in 0..40 {
                if epoch == 5 {
                    u.plant();
                }
                u.step();
            }
            for byte in [u.soup(), u.families()].concat() {
                hash = (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(hash, GROWN, "{hash:#x}");
    }

    #[test]
    fn planted_replicators_take_over() {
        takes_over("bff_noheads", 2048, 0);
        takes_over("forth", 64, 32);
        takes_over("subleq", 2048, 0);
    }
}
