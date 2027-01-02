//! The soup: programs that meet in pairs, run joined together, and part.
//!
//! Everything random is a pure function of the seed, the epoch and a position, in
//! exactly the original's way. So runs match it byte for byte, on any number of
//! threads.

use rayon::prelude::*;

use crate::rng::{seed_fn, splitmix64};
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
    /// What [`Soup::step`] runs programs in. A rule of your own decides for itself.
    pub language: Language,
    pub seed: u64,
    /// The chance that a byte is replaced by a random one, per epoch.
    pub mutation: f64,
    /// The most steps a pair may run for in [`Soup::step`].
    pub steps: u32,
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
        }
    }
}

/// Nothing is hidden. Save these four and you can carry on later. Clone them and you
/// can try two futures.
#[derive(Clone)]
pub struct Soup {
    pub config: Config,
    /// Epochs run so far.
    pub epoch: u64,
    /// Instructions run so far.
    pub ops: u64,
    pub programs: Vec<[u8; PROGRAM]>,
}

/// Two programs that meet.
pub struct Meeting<'a, S = ()> {
    /// Where the two are in [`Soup::programs`]. A grid is numbered row by row.
    pub places: [usize; 2],
    /// Their bytes, joined. Both take back what a rule leaves here.
    pub tape: &'a mut [u8; TAPE],
    /// A random number for this meeting, should a rule need one. The same seed gives the
    /// same numbers. [`crate::rng::splitmix64`] makes more of them out of it.
    pub random: u64,
    /// What you keep about each of them (see [`Soup::step_with_state`]).
    pub state: [&'a mut S; 2],
}

impl Soup {
    pub fn new(config: Config) -> Self {
        let n = config.world.programs();
        assert!(
            n > 0 && n.is_multiple_of(2),
            "programs meet in pairs, so there must be an even number of them"
        );
        let base = (n as u64 * PROGRAM as u64).wrapping_mul(seed_fn(config.seed, 0));
        let byte = |i: usize| splitmix64(base.wrapping_add(i as u64)) as u8;
        Soup {
            programs: (0..n)
                .map(|p| std::array::from_fn(|i| byte(p * PROGRAM + i)))
                .collect(),
            epoch: 0,
            ops: 0,
            config,
        }
    }

    /// Run one epoch: programs mutate, pair up, run joined together and part again.
    #[track_caller]
    pub fn step(&mut self) {
        let Config {
            language, steps, ..
        } = self.config.clone();
        self.step_with(|pair| language.run(pair.tape, steps));
    }

    /// Run one epoch by a rule of your own. It gets every two programs that meet, does
    /// what it likes with their bytes, and returns how many instructions ran, which only
    /// [`Soup::ops`] keeps track of.
    ///
    /// Meetings happen side by side, in no particular order. So that a seed always gives
    /// the same soup, a rule should depend on nothing but the meeting and things that
    /// stay as they are for the whole epoch.
    #[track_caller]
    pub fn step_with(&mut self, rule: impl Fn(Meeting) -> u32 + Sync) {
        self.step_with_state(&mut vec![(); self.programs.len()], rule);
    }

    /// The same, with something of your own for every program, such as its energy. A
    /// rule can read and change what belongs to the two that meet.
    #[track_caller]
    pub fn step_with_state<S: Send>(
        &mut self,
        state: &mut [S],
        rule: impl Fn(Meeting<S>) -> u32 + Sync,
    ) {
        let n = self.programs.len();
        let world = self.config.world.programs();
        assert_eq!(n, world, "programs in the soup, and in its world");
        assert_eq!(n, state.len(), "programs in the soup, and states for them");
        let (order, meetings) = self.pair_up();
        let now = seed_fn(self.config.seed, self.epoch);
        let chance = (self.config.mutation * (1u64 << 30) as f64).round() as u64;
        let ops = two_by_two(self.programs.iter_mut().zip(state), &order)
            .into_par_iter()
            .enumerate()
            .map(|(k, [(a, mine), (b, theirs)])| {
                let pair = [a, b];
                let mut tape = join(&pair);
                let key = now.wrapping_mul(n as u64).wrapping_add(k as u64);
                mutate(&mut tape, key, chance);
                let mut ran = 0;
                if k < meetings {
                    let places = [order[2 * k] as usize, order[2 * k + 1] as usize];
                    ran = rule(Meeting {
                        places,
                        tape: &mut tape,
                        random: seed_fn(now, places[0] as u64),
                        state: [mine, theirs],
                    });
                }
                part(&tape, pair);
                ran as u64
            });
        self.ops += ops.sum::<u64>();
        self.epoch += 1;
    }

    /// Programs two by two, and how many of these pairs meet. The rest only mutate.
    fn pair_up(&self) -> (Vec<u32>, usize) {
        let (seed, epoch) = (self.config.seed, self.epoch);
        let queue = shuffled(self.programs.len(), seed, epoch);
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
        let bytes = self.programs.as_flattened().iter();
        bytes.fold(0xcbf2_9ce4_8422_2325, |h, &b| {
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

/// Hand out the items pair by pair.
fn two_by_two<T>(items: impl Iterator<Item = T>, order: &[u32]) -> Vec<[T; 2]> {
    let mut items: Vec<Option<T>> = items.map(Some).collect();
    let mut take = |i: u32| items[i as usize].take().unwrap();
    let (pairs, _) = order.as_chunks();
    pairs.iter().map(|pair| pair.map(&mut take)).collect()
}

/// Put two programs on one tape, or what belongs to their bytes.
pub(crate) fn join<T: Copy + Default>(pair: &[&mut [T; PROGRAM]; 2]) -> [T; TAPE] {
    let mut tape = [T::default(); TAPE];
    tape[..PROGRAM].copy_from_slice(pair[0]);
    tape[PROGRAM..].copy_from_slice(pair[1]);
    tape
}

pub(crate) fn part<T: Copy>(tape: &[T; TAPE], pair: [&mut [T; PROGRAM]; 2]) {
    pair[0].copy_from_slice(&tape[..PROGRAM]);
    pair[1].copy_from_slice(&tape[PROGRAM..]);
}

fn mutate(tape: &mut [u8; TAPE], key: u64, chance: u64) {
    if chance == 0 {
        return;
    }
    let base = key.wrapping_mul(TAPE as u64);
    for (i, byte) in tape.iter_mut().enumerate() {
        let draw = splitmix64(base.wrapping_add(i as u64));
        if (draw >> 8) & ((1 << 30) - 1) < chance {
            *byte = draw as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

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

    const WORLDS: [World; 2] = [
        World::Mixed { programs: 512 },
        World::Grid {
            width: 32,
            height: 16,
        },
    ];

    fn soup(world: World) -> Soup {
        Soup::new(Config {
            world,
            ..Config::default()
        })
    }

    #[test]
    fn threads_never_change_a_run() {
        for world in WORLDS {
            let grow = |threads| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(threads);
                pool.build().unwrap().install(|| {
                    let (mut soup, language) = (soup(world), Language::default());
                    let mut energy = vec![1000; 512];
                    for _ in 0..16 {
                        soup.step();
                        soup.step_with_state(&mut energy, |pair| {
                            let tired = pair.random.is_multiple_of(10);
                            let steps = if tired { 0 } else { *pair.state[0] };
                            let ran = language.run(pair.tape, steps);
                            *pair.state[0] -= ran;
                            *pair.state[1] += ran;
                            ran
                        });
                    }
                    (soup.fingerprint(), soup.ops, energy)
                })
            };
            let one = grow(1);
            assert!(one == grow(2) && one == grow(7), "{world:?}");
        }
    }

    #[test]
    fn a_rule_sees_every_pair_once() {
        for world in WORLDS {
            let mut soup = soup(world);
            soup.config.mutation = 0.0;
            let before = soup.programs.clone();
            let mut visits: Vec<(usize, u32)> = (0..512).map(|place| (place, 0)).collect();
            soup.step_with_state(&mut visits, |pair| {
                let [a, b] = pair.places;
                assert!(pair.tape[..PROGRAM] == before[a] && pair.tape[PROGRAM..] == before[b]);
                assert!(pair.state[0].0 == a && pair.state[1].0 == b);
                pair.state.into_iter().for_each(|(_, visits)| *visits += 1);
                // The two swap places.
                pair.tape.rotate_left(PROGRAM);
                3
            });
            let met = visits.iter().filter(|(_, visits)| *visits == 1).count();
            let alone = visits.iter().filter(|(_, visits)| *visits == 0).count();
            assert!(met + alone == 512 && met > 256, "{world:?}: {met} met");
            assert_eq!(alone == 0, matches!(world, World::Mixed { .. }));
            assert_eq!(soup.ops, 3 * met as u64 / 2);
            let moved = soup
                .programs
                .iter()
                .zip(&before)
                .filter(|(now, then)| now != then);
            assert_eq!(
                moved.count(),
                met,
                "{world:?}: a program moved without a meeting"
            );
        }
    }

    #[test]
    fn every_meeting_has_its_own_random_number() {
        for world in WORLDS {
            let (mut soup, mut seen) = (soup(world), HashSet::new());
            let mut drawn = vec![0; 512];
            for _ in 0..8 {
                soup.step_with_state(&mut drawn, |pair| {
                    *pair.state[0] = pair.random;
                    1
                });
                seen.extend(drawn.iter().copied().filter(|number| *number > 0));
            }
            // The soup counts one instruction per meeting.
            assert_eq!(seen.len() as u64, soup.ops, "{world:?}");
        }
    }
}
