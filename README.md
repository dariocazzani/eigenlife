# Eigenlife

**Watch self-replicating programs emerge from a soup of random bytes.**

[![ci](https://github.com/dariocazzani/eigenlife/actions/workflows/ci.yml/badge.svg)](https://github.com/dariocazzani/eigenlife/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)
[![paper](https://img.shields.io/badge/paper-arXiv%3A2406.19108-b31b1b)](https://arxiv.org/abs/2406.19108)

> **Try it:** <https://dariocazzani.github.io/eigenlife/>. It runs in your browser,
> with nothing to install. Watch life start by itself, or press **Plant a
> replicator** if you can't wait.

![A soup on a grid comes alive by itself. One family grows from a single spot, branches and takes over](docs/eigenlife.webp)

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
it, color the soup by family, and share a link that grows the same universe again.
It has two worlds:

- **Mixed**: every program can meet every other.
- **Grid**: programs only meet others up to two steps away, so families spread in
  waves and compete for space.

## Languages

What a byte does depends on the language. Eigenlife has all 13 of the original
code. `eigenlife languages` lists them, and `--lang` picks one, as does the menu on
the page.

- **BFF** is a variant of Brainfuck, with two heads and ten instructions
  (`[ ] + - . , < > { }`). It comes in seven versions. In the paper's own,
  `bff_noheads`, every other byte does nothing. In `bff_noheads_4bit` most bytes are
  instructions, and life appears much sooner.
- **Forth** works on a stack, and comes in four. In the paper's, `forthtrivial`, a
  single byte can copy itself.
- **SUBLEQ** and **RSUBLEQ4** have one instruction each. They are the paper's
  counterexample: replicators can be written, but were never seen to appear. The
  shortest the authors wrote for SUBLEQ takes 60 bytes.
  [Ours](crates/eigenlife/src/subleq.rs) takes 43.

You can also make your own BFF. [A small text file](crates/eigenlife/languages) says
which bytes stand for which instruction, and `--lang` takes its path.

## How it works

- **Running**: a pair runs for at most 8,192 steps.
- **Mutation**: each byte of a pair has a 1 in 4,096 chance per epoch of being
  replaced. Set it to 0 to see that life doesn't need it.
- **Complexity** is the gap between the soup's byte entropy and its compressed
  size. Random bytes score close to 0. Following the paper, a soup counts as alive
  once it reaches 1.

## Results

Both in the paper's language:

| Experiment | Runs | Came alive | Alive at the end |
|---|---|---|---|
| Mixed soup, 131,072 programs | 24 soups, 16,384 epochs | 10 (42%) | 7 |
| Grid, 240 by 135 programs | 6 soups, 65,536 epochs | 2 | 1 |

The paper reports that 40% of mixed soups come alive within 16,000 epochs, so ours
agree, although with 24 soups any rate from 25% to 61% would fit. Life can also die
out again, which the last column shows.

```sh
target/release/eigenlife sweep --runs 24 --epochs 16384 --out data/sweep.csv
target/release/eigenlife sweep --runs 6 --epochs 65536 --interval 512 --grid 240x135 --out data/grid.csv
```

## Faithful to the original

Soups match the [original C++ code](https://github.com/paradigms-of-intelligence/cubff)
byte for byte, in all 13 languages, mixed or on a grid. Before every merge,
[a test](crates/eigenlife/tests/reference.rs) compares them with fingerprints
[made by the original](scripts/reference.sh). `self-rep` finds as many replicators in
a planted soup as the original does. The same seed gives the same soup on any number
of threads, and in the browser.

One thing differs: complexity uses a pure-Rust compressor, whose sizes are within
about 1% of the original's.

## Try it locally

```sh
cargo build --release

sh scripts/build-web.sh && python3 -m http.server -d site 8080    # the page
target/release/eigenlife-dash                                     # native app, with Replay
target/release/eigenlife run --seed 42 --out data/run.jsonl       # one soup
target/release/eigenlife run --grid 240x135 --lang forth          # a grid, in Forth
target/release/eigenlife self-rep --seed 0 --epoch 2432           # who replicates?
target/release/eigenlife run-single '[[{.>]-]'                    # what does this program do?
```

Building the page needs `wasm-bindgen` 0.2.130. To record a run for Replay, save its
metrics and snapshots to the paths the native app opens by default:

```sh
target/release/eigenlife run --num 16384 --epochs 4096 --trace \
  --out data/demo.jsonl --snapshots data/snaps-demo --snapshot-interval 64
```

You only need `env.sh` if you keep the Rust toolchain inside this folder.

## Metrics

`run --out` writes one JSON line per measurement: `epoch`, `brotli_size`,
`brotli_bpb`, `h0`, `higher_entropy`, `zero_frac`, `unique_tokens`, `ops` and
`soup_hash`.

- `higher_entropy` is the complexity described above.
- `unique_tokens` (with `--trace`) counts the distinct bytes left in the soup when
  copies of the same byte count once. It collapses when one family takes over, but it
  also falls slowly in soups that never come alive. It can't follow bytes that travel
  over Forth's stack or through SUBLEQ's subtractions.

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
