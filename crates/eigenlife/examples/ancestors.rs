//! Family names. Everyone starts with their own, and whoever overwrites most of a program
//! passes theirs on. Once life takes over, one or two are left.
//!
//!     cargo run --release --example ancestors

use std::collections::HashSet;

use eigenlife::trace::Tracer;
use eigenlife::{Config, Language, Soup, World, PROGRAM, TAPE};

/// For every byte on the tape, whether it came from the second program.
struct Origins([bool; TAPE]);

impl Tracer for Origins {
    fn copy(&mut self, to: usize, from: usize) {
        self.0[to] = self.0[from];
    }
    fn edit(&mut self, _at: usize, _value: u8) {}
}

fn main() {
    let language = Language::named("bff_noheads_4bit").unwrap();
    let mut soup = Soup::new(Config {
        world: World::Mixed { programs: 8192 },
        seed: 4,
        ..Config::default()
    });
    let mut names: Vec<usize> = (0..soup.programs.len()).collect();
    while soup.epoch < 300 {
        soup.step_with_state(&mut names, |pair| {
            let mut origins = Origins(std::array::from_fn(|i| i >= PROGRAM));
            let ran = language.run_traced(pair.tape, 8192, &mut origins);
            let before = [*pair.state[0], *pair.state[1]];
            for (name, half) in pair.state.into_iter().zip(origins.0.chunks(PROGRAM)) {
                let from_second = half.iter().filter(|second| **second).count();
                *name = before[(from_second > PROGRAM / 2) as usize];
            }
            ran
        });
        if soup.epoch.is_multiple_of(25) {
            let left = names.iter().collect::<HashSet<_>>().len();
            let complexity = soup.measure().complexity;
            println!(
                "epoch {:>3}  complexity {complexity:>4.1}  {left:>4} names",
                soup.epoch
            );
        }
    }
}
