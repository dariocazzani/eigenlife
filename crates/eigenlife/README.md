# The eigenlife library

Grow soups of self-replicating programs from your own code, by your own rules.

```toml
[dependencies]
eigenlife = { git = "https://github.com/dariocazzani/eigenlife" }
```

Add a `rev` to pin the version, so that your results can be rerun later.

## Grow a soup

```rust
use eigenlife::{Config, Language, Soup, World};

let dense = Language::named("bff_noheads_4bit").unwrap();
let mut soup = Soup::new(Config {
    world: World::Grid { width: 64, height: 32 },
    language: dense.clone(),
    seed: 1,
    ..Config::default()
});
// Plant a program that copies itself. It often dies out, but not with this seed.
soup.programs[1000] = dense.replicator(0).unwrap();
while soup.epoch < 100 {
    soup.step();
}
// From 1 up, a soup counts as alive.
println!("complexity {:.2}", soup.measure().complexity);
let replicators = soup.replicators(|tape| dense.run(tape, 8192));
println!("{} programs copy themselves", replicators.len());
```

A soup is four public fields: its `config`, the `epoch` it has reached, how many
instructions it has run (`ops`) and its `programs`. There is nothing else to it. Save
them, and you can carry on later. Clone a soup and change one byte, and you can see
what difference that byte makes.

`step` follows the original "Computational Life" code (arXiv 2406.19108) byte for byte,
which [a test] checks in all 13 of its languages.

## Make your own rules

In every epoch some bytes mutate, programs pair up, and each pair runs in the language of
the soup. With `step_with`, what happens in a pair is up to you:

```rust
use eigenlife::{Config, Language, Soup};

let forth = Language::named("forth").unwrap();
let mut soup = Soup::new(Config::default());

// The first 1,000 places get little time to run.
soup.step_with(|pair| {
    let steps = if pair.places[0] < 1000 { 100 } else { 8192 };
    forth.run(pair.tape, steps)
});

// One meeting in ten doesn't happen.
soup.step_with(|pair| {
    let steps = if pair.random % 10 == 0 { 0 } else { 8192 };
    forth.run(pair.tape, steps)
});

// Every program owns some energy, and running costs it.
let mut energy = vec![1000; soup.programs.len()];
soup.step_with_state(&mut energy, |pair| {
    let [mine, _partners] = pair.state;
    let ran = forth.run(pair.tape, *mine);
    *mine -= ran;
    ran
});
```

Your function gets a `Meeting`: where the two programs are, their 128 bytes, a random
number, and what you keep about each of them. Whatever it leaves on the tape goes back to
the two programs. It returns how many instructions ran, for the soup's `ops`.

| To change | use | as in |
|---|---|---|
| what bytes do | [a text file] for a variant of BFF, or any function that rewrites a tape | [`language`], where one instruction is enough for life |
| what a place is like | `places` | [`land`], where life stops at the edge of the poor land |
| what programs own | `step_with_state` | [`energy`], where life needs an income |
| what you measure | the soup's fields, or `run_traced` to watch bytes move | [`ancestors`], where 8,192 families become one |

To run one, clone the repository and try `cargo run --release --example land`. Who meets
whom is the one thing you can only pick, not make: any two programs, or neighbours on a
grid.

## Good to know

- **The same seed gives the same soup, on any machine.** That holds as long as a rule
  depends only on the meeting and on things that stay the same for the whole epoch. If
  it needs chance, `random` is made for that.
- **Meetings run in parallel.** To add something up over all of them, keep it in the
  state or use an atomic counter.
- **On a grid, about a quarter of the programs find no partner in an epoch.** They still
  mutate, but no rule gets to see them.
- **The interface is young.** Until version 1.0, a new minor version may change it.

[a test]: https://github.com/dariocazzani/eigenlife/blob/main/crates/eigenlife/tests/reference.rs
[a text file]: https://github.com/dariocazzani/eigenlife/tree/main/crates/eigenlife/languages
[`language`]: https://github.com/dariocazzani/eigenlife/blob/main/crates/eigenlife/examples/language.rs
[`land`]: https://github.com/dariocazzani/eigenlife/blob/main/crates/eigenlife/examples/land.rs
[`energy`]: https://github.com/dariocazzani/eigenlife/blob/main/crates/eigenlife/examples/energy.rs
[`ancestors`]: https://github.com/dariocazzani/eigenlife/blob/main/crates/eigenlife/examples/ancestors.rs
