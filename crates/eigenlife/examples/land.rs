//! Poor land and rich land. A rule knows where the two programs are, so it can treat
//! the left half of a grid differently from the right.
//!
//! Life starts at the right edge. With 128 steps per meeting it can't settle in the
//! left half, and with 256 it can.
//!
//!     cargo run --release --example land

use eigenlife::{Config, Language, Soup, World};

const WIDTH: usize = 120;
const HEIGHT: usize = 40;

fn main() {
    let language = Language::named("bff_noheads_4bit").unwrap();
    for poor in [128, 256] {
        let mut soup = Soup::new(Config {
            world: World::Grid {
                width: WIDTH,
                height: HEIGHT,
            },
            ..Config::default()
        });
        for row in soup.programs.chunks_mut(WIDTH).step_by(5) {
            row[WIDTH - 1] = language.replicator(0).unwrap();
        }
        while soup.epoch < 400 {
            soup.step_with(|pair| {
                let left = pair.places[0] % WIDTH < WIDTH / 2;
                language.run(pair.tape, if left { poor } else { 8192 })
            });
        }
        println!("{poor} steps on the left, 8192 on the right. # is a program that copies itself:");
        draw(&soup, &language);
    }
}

/// Every other program of every fourth row.
fn draw(soup: &Soup, language: &Language) {
    let mut map = vec![' '; soup.programs.len()];
    for (place, _score) in soup.replicators(|tape| language.run(tape, 8192)) {
        map[place] = '#';
    }
    for row in map.chunks(WIDTH).step_by(4) {
        println!("|{}|", row.iter().step_by(2).collect::<String>());
    }
}
