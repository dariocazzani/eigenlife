# Eigenlife

**Watch self-replicating programs emerge from a soup of random bytes.**

[![ci](https://github.com/dariocazzani/eigenlife/actions/workflows/ci.yml/badge.svg)](https://github.com/dariocazzani/eigenlife/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)
[![paper](https://img.shields.io/badge/paper-arXiv%3A2406.19108-b31b1b)](https://arxiv.org/abs/2406.19108)

> **Try it:** <https://dariocazzani.github.io/eigenlife/>. It runs in your browser,
> with nothing to install. Press **Plant a replicator** and watch it spread.

![A soup on a grid, with planted replicators spreading through it](docs/eigenlife.webp)

Eigenlife is an engine for computational life, written in Rust. It starts by
reproducing *Computational Life: How Well-formed, Self-replicating Programs Emerge
from Simple Interaction* (Agüera y Arcas et al., arXiv 2406.19108), and it is
growing into a small library that other projects can build on. [PLAN.md](PLAN.md)
says where it is going and what is done.

## What you are looking at

A *soup* is thousands of tiny programs, 64 bytes each, random at the start. Every
epoch they meet in random pairs. The two are joined into one 128-byte tape that
runs, and can rewrite both halves. There are no goals and no score.

Mostly nothing happens. Sometimes a program appears that copies itself over its
partner, and its copies take over the soup.

On the page you can zoom in until the dots turn into code, click a program to read
it, color the soup by lineage, and share a link that grows the same universe again.
It has two worlds:

- **Mixed**: every program can meet every other.
- **Grid**: programs only meet their neighbours, so lineages spread in waves and
  compete for space.

## How it works

- **Programs** are written in BFF, a variant of Brainfuck with ten instructions
  (`[ ] + - . , < > { }`). Every other byte does nothing. A pair runs for at most
  8,192 steps, or until a bracket has no match.
- **Mutation**: each byte of a pair has a 1 in 4,096 chance per epoch of being
  replaced. Set it to 0 to see that life doesn't need it.
- **Complexity** is the gap between the soup's byte entropy and its compressed
  size. Random bytes score close to 0. Following the paper, a soup counts as alive
  once it reaches 1.
- **rSUBLEQ4** (`--backend subleq`) is the paper's counterexample: a language in
  which replicators can be written, but were never seen to appear.

## Results

| Experiment | Runs | Alive at the end |
|---|---|---|
| Mixed soup, 131,072 programs | 24 soups, 16,384 epochs | 7 |
| Grid, 240 by 135 programs | 6 soups, 65,536 epochs | 3, alive from epochs 8,192, 25,088 and 57,344 |

These can't be compared with the paper's 40% yet. The paper counts every soup that
comes alive, and in a partial rerun three of ours (seeds 8, 16 and 21) came alive
and had died out by the end. A full rerun that counts both is next. An earlier version of this page gave takeover epochs for the mixed soups.
Ignore them: the detector also fired on soups that never came alive.

```sh
target/release/eigenlife sweep --runs 24 --epochs 16384 --num 131072 --out data/sweep.csv
for seed in 0 1 2 3 4 5; do
  target/release/eigenlife spatial --seed $seed --epochs 65536 --interval 512 --out data/grid-$seed.jsonl
done
```

## Faithful to the original

Mixed soups match the [original C++ code](https://github.com/paradigms-of-intelligence/cubff)
byte for byte. [A test](crates/eigenlife/tests/reference.rs) compares three of them
with fingerprints made by the original on every push: random BFF, BFF with a
replicator planted in it, and random rSUBLEQ4. `self-rep` finds as many replicators
in the planted soup as the original does. The same seed gives the same soup on
any number of threads.

Two things differ:

- Complexity uses a pure-Rust compressor, whose sizes land within about 0.1% of the
  original's.
- Our grid wraps around at the edges. The original's has walls, so grid runs don't
  match it yet.

## Try it locally

```sh
cargo build --release

sh scripts/build-web.sh && python3 -m http.server -d site 8080           # the page
target/release/eigenlife-dash                                            # native app, with Replay
target/release/eigenlife run --seed 42 --out data/run.jsonl              # one soup
target/release/eigenlife spatial --seed 0 --interval 512                 # one grid
target/release/eigenlife run --backend subleq --num 4096 --epochs 512    # rSUBLEQ4
target/release/eigenlife self-rep --seed 0 --num 131072 --epoch 2432     # who replicates?
```

Building the page needs `wasm-bindgen` 0.2.130. To record a run for Replay, save its
metrics and snapshots to the paths the native app opens by default:

```sh
target/release/eigenlife run --num 16384 --epochs 4096 --trace \
  --out data/demo.jsonl --snapshots data/snaps-demo --snapshot-interval 64
```

You only need `env.sh` if you keep the Rust toolchain inside this folder.

## Metrics

`run` and `spatial` write one JSON line per measurement: `epoch`, `brotli_size`,
`brotli_bpb`, `h0`, `higher_entropy`, `zero_frac`, `unique_tokens`, `ops` and
`soup_hash`.

- `higher_entropy` is the complexity described above.
- `unique_tokens` (with `--trace`) counts the distinct bytes left in the soup when
  copies of the same byte count once. It collapses when one lineage takes over, but it also
  falls slowly in soups that never come alive.

## Layout

```
crates/eigenlife         the engine: languages, soups, metrics
crates/eigenlife-cli     the `eigenlife` command
crates/eigenlife-dash    native app
crates/eigenlife-wasm    the engine, for the page
site                     the page: plain HTML, CSS and JavaScript (only the engine is built)
```

## Citation

```bibtex
@misc{aguera2024computationallife,
  title   = {Computational Life: How Well-formed, Self-replicating Programs
             Emerge from Simple Interaction},
  author  = {Blaise Ag{"u}era y Arcas and Jyrki Alakuijala and James Evans
             and Ben Laurie and Alexander Mordvintsev and Eyvind Niklasson
             and Ettore Randazzo and Luca Versari},
  year    = {2024},
  eprint  = {2406.19108},
  archive = {arXiv},
  doi     = {10.48550/arXiv.2406.19108}
}
```
