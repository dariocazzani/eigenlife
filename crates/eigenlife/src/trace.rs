//! Where bytes come from.

use rayon::prelude::*;

use crate::soup::{join, part};
use crate::{Config, Soup, PROGRAM, TAPE};

/// Watches bytes move while a tape runs. `()` watches nothing and costs nothing.
pub trait Tracer {
    fn copy(&mut self, to: usize, from: usize);
    /// The byte at `at` was worked out, not copied.
    fn edit(&mut self, at: usize, value: u8);
}

impl Tracer for () {
    #[inline(always)]
    fn copy(&mut self, _: usize, _: usize) {}
    #[inline(always)]
    fn edit(&mut self, _: usize, _: u8) {}
}

/// The paper's tracer tokens: a tag for every byte, saying when and where it first
/// appeared. Copies keep the tag, so lineages can be followed. The trail ends where a
/// byte travels by way of Forth's stack or a subtraction in SUBLEQ.
///
/// A byte that was put there from outside or by mutation gets a new tag when its program
/// next meets another, unless it's the same byte as before.
#[derive(Clone)]
pub struct Tokens(Vec<[u64; PROGRAM]>);

/// `epoch:24 | position:32 | byte:8`
fn token(epoch: u64, position: usize, byte: u8) -> u64 {
    (epoch << 40) | ((position as u64 & 0xFFFF_FFFF) << 8) | byte as u64
}

/// The epoch of bytes that were there from the start.
const START: u64 = 0xFF_FFFF;

impl Tokens {
    pub fn new(soup: &Soup) -> Self {
        let tags = |(at, program): (usize, &[u8; PROGRAM])| {
            std::array::from_fn(|i| token(START, at * PROGRAM + i, program[i]))
        };
        Tokens(soup.programs.iter().enumerate().map(tags).collect())
    }

    /// [`Soup::step`], following every byte.
    pub fn step(&mut self, soup: &mut Soup) {
        let Config {
            language, steps, ..
        } = soup.config.clone();
        let epoch = soup.epoch;
        soup.step_with_state(&mut self.0, |pair| {
            let mut tags = Tags(join(&pair.state));
            for (i, tag) in tags.0.iter_mut().enumerate() {
                // Not the byte we knew.
                if *tag as u8 != pair.tape[i] {
                    let position = pair.places[i / PROGRAM] * PROGRAM + i % PROGRAM;
                    *tag = token(epoch, position, pair.tape[i]);
                }
            }
            let ran = language.run_traced(pair.tape, steps, &mut tags);
            part(&tags.0, pair.state);
            ran
        });
    }

    /// How many bytes there are if all copies of a byte count as one.
    pub fn unique(&self) -> usize {
        let mut tokens = self.0.as_flattened().to_vec();
        tokens.par_sort_unstable();
        tokens.dedup();
        tokens.len()
    }
}

/// The tags of a pair while it runs.
struct Tags([u64; TAPE]);

impl Tracer for Tags {
    #[inline(always)]
    fn copy(&mut self, to: usize, from: usize) {
        self.0[to] = self.0[from];
    }
    /// The byte keeps its origin, so adding one and taking it away leaves no mark.
    #[inline(always)]
    fn edit(&mut self, at: usize, value: u8) {
        self.0[at] = self.0[at] & !0xFF | value as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Language, World};

    #[test]
    fn tracing_never_changes_a_run() {
        for world in [
            World::Mixed { programs: 512 },
            World::Grid {
                width: 32,
                height: 16,
            },
        ] {
            for name in Language::names() {
                let mut plain = Soup::new(Config {
                    world,
                    language: Language::named(name).unwrap(),
                    ..Config::default()
                });
                let mut traced = plain.clone();
                let mut tokens = Tokens::new(&traced);
                for _ in 0..16 {
                    plain.step();
                    tokens.step(&mut traced);
                }
                assert!(
                    plain.programs == traced.programs && plain.ops == traced.ops,
                    "{name} {world:?}"
                );
            }
        }
    }

    #[test]
    fn new_bytes_get_tokens_of_their_own() {
        let mut soup = Soup::new(Config {
            world: World::Mixed { programs: 512 },
            steps: 0,
            ..Config::default()
        });
        // Say that every byte is a copy of a single 0. The soup shows otherwise.
        let mut tokens = Tokens(vec![[0; PROGRAM]; 512]);
        tokens.step(&mut soup);
        let bytes = soup.programs.as_flattened();
        let new = bytes.iter().filter(|byte| **byte != 0).count();
        assert_eq!(tokens.unique(), new + 1);
    }

    #[test]
    fn copies_keep_their_tokens() {
        let mut soup = Soup::new(Config {
            world: World::Mixed { programs: 512 },
            ..Config::default()
        });
        let replicator = soup.config.language.replicator(0).unwrap();
        soup.programs[..32].fill(replicator);
        let mut tokens = Tokens::new(&soup);
        assert_eq!(tokens.unique(), 512 * PROGRAM);
        for _ in 0..64 {
            tokens.step(&mut soup);
        }
        // Everyone meets someone in a mixed soup, so no tag can be out of date.
        let tags = tokens.0.as_flattened().iter().map(|tag| *tag as u8);
        assert!(tags.eq(soup.programs.as_flattened().iter().copied()));
        let left = tokens.unique();
        assert!(left < 512 * PROGRAM / 4, "{left} tokens");
    }
}
