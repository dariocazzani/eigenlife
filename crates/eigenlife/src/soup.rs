//! The soup: programs that meet in pairs, run joined together, and part.
//!
//! Everything random is a pure function of the seed, the epoch and a position, in
//! exactly the original's way. So runs match it byte for byte, on any number of
//! threads.

use rayon::prelude::*;

use crate::rng::{seed_fn, splitmix64};
use crate::trace::{self, Tracer};
use crate::{Language, PROGRAM, TAPE};

/// Who can meet whom.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum World {
    /// Any two programs.
    Mixed { programs: usize },
    /// Programs at most two steps apart, diagonals included. The edges are walls.
    Grid { width: usize, height: usize },
}

const REACH: usize = 2;

impl World {
    pub fn programs(self) -> usize {
        match self {
            World::Mixed { programs } => programs,
            World::Grid { width, height } => width * height,
        }
    }
}

#[derive(Clone)]
pub struct Config {
    pub world: World,
    pub language: Language,
    pub seed: u64,
    /// The chance that a byte is replaced by a random one, per epoch.
    pub mutation: f64,
    /// The most steps a pair may run for.
    pub steps: u32,
    /// Follow where bytes come from (see [`crate::trace`]).
    pub trace: bool,
}

/// The paper's default, about 0.024%.
pub const MUTATION: f64 = 1.0 / 4096.0;

impl Default for Config {
    /// The paper's setup.
    fn default() -> Self {
        Config {
            world: World::Mixed { programs: 1 << 17 },
            language: Language::default(),
            seed: 0,
            mutation: MUTATION,
            steps: 1 << 13,
            trace: false,
        }
    }
}

pub struct Soup {
    pub config: Config,
    /// Epochs run so far.
    pub epoch: u64,
    /// Instructions run so far.
    pub ops: u64,
    /// All programs, one after the other.
    pub bytes: Vec<u8>,
    /// A tracer token for every byte, if asked for. Whoever writes to `bytes` has to
    /// keep these up to date.
    pub tokens: Option<Vec<u64>>,
    /// Room for the pairs while they run, and for their tokens.
    tapes: Vec<[u8; TAPE]>,
    tagged: Vec<[u64; TAPE]>,
}

impl Soup {
    pub fn new(config: Config) -> Self {
        let programs = config.world.programs();
        assert!(
            programs > 0 && programs.is_multiple_of(2),
            "programs meet in pairs, so there must be an even number of them"
        );
        let base = (programs as u64 * PROGRAM as u64).wrapping_mul(seed_fn(config.seed, 0));
        let bytes: Vec<u8> = (0..(programs * PROGRAM) as u64)
            .map(|i| splitmix64(base.wrapping_add(i)) as u8)
            .collect();
        let tokens = config.trace.then(|| {
            bytes
                .iter()
                .enumerate()
                .map(|(i, &b)| trace::token(trace::START, i as u64, b))
                .collect()
        });
        Soup {
            epoch: 0,
            ops: 0,
            tapes: vec![[0; TAPE]; programs / 2],
            tagged: Vec::new(),
            bytes,
            tokens,
            config,
        }
    }

    pub fn programs(&self) -> usize {
        self.config.world.programs()
    }

    /// Run one epoch: every pair mutates, runs and parts again.
    pub fn step(&mut self) {
        let (order, meetings) = self.pair_up();
        let key = seed_fn(self.config.seed, self.epoch).wrapping_mul(self.programs() as u64);
        let Soup {
            config,
            epoch,
            bytes,
            tokens,
            tapes,
            tagged,
            ..
        } = self;
        let chance = (config.mutation * (1u64 << 30) as f64).round() as u64;
        let epoch = *epoch;
        let pair = |k: usize| [order[2 * k] as usize, order[2 * k + 1] as usize];

        self.ops += if let Some(tokens) = tokens {
            tagged.resize(tapes.len(), [0; TAPE]);
            let (from, tags) = (&*bytes, &*tokens);
            let ops = tapes
                .par_iter_mut()
                .zip(tagged.par_iter_mut())
                .enumerate()
                .map(|(k, (tape, tag))| {
                    gather(from, pair(k), tape);
                    gather(tags, pair(k), tag);
                    mutate(tape, key.wrapping_add(k as u64), chance, |i, byte| {
                        let position = pair(k)[i / PROGRAM] * PROGRAM + i % PROGRAM;
                        tag[i] = trace::token(epoch, position as u64, byte);
                    });
                    meet(config, k < meetings, tape, tag)
                });
            let ops = ops.sum::<u64>();
            tagged
                .iter()
                .enumerate()
                .for_each(|(k, tag)| scatter(tokens, pair(k), tag));
            ops
        } else {
            let from = &*bytes;
            let ops = tapes.par_iter_mut().enumerate().map(|(k, tape)| {
                gather(from, pair(k), tape);
                mutate(tape, key.wrapping_add(k as u64), chance, |_, _| {});
                meet(config, k < meetings, tape, &mut ())
            });
            ops.sum::<u64>()
        };
        tapes
            .iter()
            .enumerate()
            .for_each(|(k, tape)| scatter(bytes, pair(k), tape));
        self.epoch += 1;
    }

    /// Programs two by two, and how many of these pairs meet. The rest only mutate.
    fn pair_up(&self) -> (Vec<u32>, usize) {
        let (seed, epoch) = (self.config.seed, self.epoch);
        let queue = shuffled(self.programs(), seed, epoch);
        let World::Grid { width, height } = self.config.world else {
            let pairs = queue.len() / 2;
            return (queue, pairs);
        };
        let mut met = vec![false; queue.len()];
        let mut order = Vec::with_capacity(queue.len());
        for me in queue {
            let pick = seed_fn(seed, seed_fn(seed, epoch) ^ seed_fn(seed, me as u64));
            let other = neighbour(width, height, me as usize, pick);
            if !met[me as usize] && !met[other] {
                (met[me as usize], met[other]) = (true, true);
                order.extend([me, other as u32]);
            }
        }
        let meetings = order.len() / 2;
        order.extend((0..).zip(met).filter(|(_, met)| !met).map(|(i, _)| i));
        (order, meetings)
    }

    /// FNV-1a, to compare soups.
    pub fn fingerprint(&self) -> u64 {
        self.bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}

/// The numbers below `n` in a random order.
fn shuffled(n: usize, seed: u64, epoch: u64) -> Vec<u32> {
    let mut order: Vec<u32> = (0..n as u32).collect();
    for i in (0..n as u64).rev() {
        let j = splitmix64(seed_fn(seed, epoch.wrapping_mul(n as u64).wrapping_add(i))) % (i + 1);
        order.swap(i as usize, j as usize);
    }
    order
}

/// One of the programs within reach, numbered row by row.
fn neighbour(width: usize, height: usize, me: usize, pick: u64) -> usize {
    let (x, y) = (me % width, me / width);
    let (left, top) = (x.saturating_sub(REACH), y.saturating_sub(REACH));
    let across = (x + REACH).min(width - 1) - left + 1;
    let down = (y + REACH).min(height - 1) - top + 1;
    let mut k = (pick % (across * down - 1) as u64) as usize;
    // Step over myself.
    k += (k >= (y - top) * across + (x - left)) as usize;
    (top + k / across) * width + left + k % across
}

fn gather<T: Copy>(soup: &[T], pair: [usize; 2], tape: &mut [T; TAPE]) {
    for (half, program) in pair.into_iter().enumerate() {
        tape[half * PROGRAM..][..PROGRAM].copy_from_slice(&soup[program * PROGRAM..][..PROGRAM]);
    }
}

fn scatter<T: Copy>(soup: &mut [T], pair: [usize; 2], tape: &[T; TAPE]) {
    for (half, program) in pair.into_iter().enumerate() {
        soup[program * PROGRAM..][..PROGRAM].copy_from_slice(&tape[half * PROGRAM..][..PROGRAM]);
    }
}

fn mutate(tape: &mut [u8; TAPE], key: u64, chance: u64, mut changed: impl FnMut(usize, u8)) {
    if chance == 0 {
        return;
    }
    let base = key.wrapping_mul(TAPE as u64);
    for (i, byte) in tape.iter_mut().enumerate() {
        let draw = splitmix64(base.wrapping_add(i as u64));
        if (draw >> 8) & ((1 << 30) - 1) < chance {
            *byte = draw as u8;
            changed(i, *byte);
        }
    }
}

fn meet<T: Tracer>(config: &Config, meets: bool, tape: &mut [u8; TAPE], tracer: &mut T) -> u64 {
    if meets {
        config.language.run(tape, config.steps, tracer) as u64
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_close_and_all_reachable() {
        for (me, count) in [(0, 8), (2, 14), (22, 24)] {
            let mut seen: Vec<usize> = (0..1000).map(|pick| neighbour(10, 5, me, pick)).collect();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), count);
            for n in seen {
                assert!(
                    n != me && (n % 10).abs_diff(me % 10) <= 2 && (n / 10).abs_diff(me / 10) <= 2
                );
            }
        }
    }

    #[test]
    fn threads_never_change_a_run() {
        for world in [
            World::Mixed { programs: 512 },
            World::Grid {
                width: 32,
                height: 16,
            },
        ] {
            let grow = |threads| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(threads);
                pool.build().unwrap().install(|| {
                    let mut soup = Soup::new(Config {
                        world,
                        ..Config::default()
                    });
                    (0..16).for_each(|_| soup.step());
                    (soup.fingerprint(), soup.ops)
                })
            };
            assert!(grow(1) == grow(2) && grow(1) == grow(7), "{world:?}");
        }
    }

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
                let grow = |trace, late| {
                    let language = Language::named(name).unwrap();
                    let mut soup = Soup::new(Config {
                        world,
                        language,
                        trace,
                        ..Config::default()
                    });
                    for epoch in 0..16 {
                        if late && epoch == 8 {
                            soup.tokens = Some(vec![0; soup.bytes.len()]);
                        }
                        soup.step();
                    }
                    soup
                };
                let (plain, traced, late) =
                    (grow(false, false), grow(true, false), grow(false, true));
                assert!(
                    plain.bytes == traced.bytes && plain.ops == traced.ops,
                    "{name} {world:?}"
                );
                assert!(
                    plain.bytes == late.bytes,
                    "{name} {world:?}, traced from halfway"
                );
                let tokens = traced.tokens.unwrap();
                assert!(
                    tokens
                        .iter()
                        .zip(&traced.bytes)
                        .all(|(t, b)| *t as u8 == *b),
                    "{name}: stale tokens"
                );
            }
        }
    }
}
