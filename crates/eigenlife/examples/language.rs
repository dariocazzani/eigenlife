//! A language of your own. Any function that rewrites a tape will do.
//!
//! This one has a single instruction. A byte that stands at the place it names copies
//! itself, so what takes over is the program 0, 1, 2, 3 and so on up to 63.
//!
//!     cargo run --release --example language

use eigenlife::{Config, Soup, World, PROGRAM, TAPE};

/// A byte below 64 copies the byte at that place to the same place in the partner. The
/// others do nothing.
fn run(tape: &mut [u8; TAPE]) -> u32 {
    let mut ran = 0;
    for i in 0..PROGRAM {
        let place = tape[i] as usize;
        if place < PROGRAM {
            tape[PROGRAM + place] = tape[place];
            ran += 1;
        }
    }
    ran
}

fn main() {
    let mut soup = Soup::new(Config {
        world: World::Mixed { programs: 8192 },
        ..Config::default()
    });
    for _ in 0..10 {
        for _ in 0..5 {
            soup.step_with(|pair| run(pair.tape));
        }
        let complexity = soup.measure().complexity;
        // Parts of a program are easily copied here, so only count those that copy whole.
        let scores = soup.replicators(run).into_iter();
        let whole = scores.filter(|(_, score)| *score == 64).count();
        println!(
            "epoch {:>2}  complexity {complexity:>4.1}  {whole:>4} copy themselves  {:?}",
            soup.epoch,
            &soup.programs[0][..12]
        );
    }
}
