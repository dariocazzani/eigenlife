//! Energy. Every program owns some, earns a little whenever it gets to run, and pays one
//! unit per instruction. How much does life need?
//!
//!     cargo run --release --example energy

use eigenlife::{Config, Language, Soup, World};
use rayon::prelude::*;

const SOUPS: u64 = 8;

/// Grow a soup for 500 epochs. Does it come alive?
fn lives(seed: u64, income: u32, language: &Language) -> bool {
    let mut soup = Soup::new(Config {
        world: World::Mixed { programs: 8192 },
        seed,
        ..Config::default()
    });
    let mut energy = vec![1000; soup.programs.len()];
    while soup.epoch < 500 {
        soup.step_with_state(&mut energy, |pair| {
            // The first of the two runs, so it earns and pays.
            let [mine, _] = pair.state;
            *mine += income;
            let ran = language.run(pair.tape, *mine);
            *mine -= ran;
            ran
        });
    }
    soup.measure().alive()
}

fn main() {
    let language = Language::named("bff_noheads_4bit").unwrap();
    for income in [0, 100, 300, 1000] {
        let seeds = (0..SOUPS).into_par_iter();
        let alive = seeds.filter(|seed| lives(*seed, income, &language)).count();
        println!("income {income:>4}: {alive} of {SOUPS} soups come alive");
    }
}
