//! `eigenlife`: grow, sweep and inspect soups of programs.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Parser, Subcommand};

use eigenlife::lang::{self, PROG_LEN};
use eigenlife::metrics;
use eigenlife::soup::{self, Config, Soup, DEFAULT_MUTATION_PROB};
use eigenlife::spatial::{SpatialConfig, SpatialSoup};

#[derive(Parser)]
#[command(name = "eigenlife", about = "Grow self-replicating programs from random bytes")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a primordial-soup simulation, streaming per-interval metrics.
    Run(RunArgs),
    /// Run a single BFF program on a 128-byte tape and show before/after.
    RunSingle {
        /// Program text: chars from []+-.,<>{} plus '0' for null.
        program: String,
        #[arg(long, default_value_t = 8192)]
        steps: usize,
    },
    /// Run many independent soups and count how many come alive, and how many last.
    Sweep(SweepArgs),
    /// Run the §2.2 spatial (toroidal, radius-2 neighbourhood) soup.
    Spatial(SpatialArgs),
    /// Re-run a soup to an epoch and score every program for self-replication.
    SelfRep(SelfRepArgs),
}

#[derive(clap::Args)]
struct RunArgs {
    #[arg(long, default_value_t = 0)]
    seed: u64,
    #[arg(long, default_value_t = 128 * 1024, value_parser = even)]
    num: usize,
    #[arg(long, default_value_t = 16_384)]
    epochs: u64,
    /// Background mutation probability per byte per epoch.
    #[arg(long, default_value_t = DEFAULT_MUTATION_PROB)]
    mut_rate: f64,
    /// Emit metrics every this many epochs.
    #[arg(long, default_value_t = 64, value_parser = clap::value_parser!(u64).range(1..))]
    interval: u64,
    /// Write metrics as JSONL to this file ('-' = stdout).
    #[arg(long)]
    out: Option<PathBuf>,
    /// Maintain tracer tokens, to count distinct lineages.
    #[arg(long)]
    trace: bool,
    /// Substrate: bff (default) or subleq.
    #[arg(long, default_value = "bff")]
    backend: String,
    /// Directory for raw soup snapshots (for dashboard playback).
    #[arg(long)]
    snapshots: Option<PathBuf>,
    #[arg(long, default_value_t = 1024, value_parser = clap::value_parser!(u64).range(1..))]
    snapshot_interval: u64,
    /// Only print a final summary line.
    #[arg(short, long)]
    quiet: bool,
}

#[derive(clap::Args)]
struct SpatialArgs {
    #[arg(long, default_value_t = 240)]
    width: usize,
    #[arg(long, default_value_t = 135)]
    height: usize,
    #[arg(long, default_value_t = 0)]
    seed: u64,
    #[arg(long, default_value_t = 16_384)]
    epochs: u64,
    #[arg(long, default_value_t = 1.0 / (256.0 * 16.0))]
    mut_rate: f64,
    #[arg(long, default_value_t = 64, value_parser = clap::value_parser!(u64).range(1..))]
    interval: u64,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long)]
    trace: bool,
    #[arg(long)]
    snapshots: Option<PathBuf>,
    #[arg(long, default_value_t = 1024, value_parser = clap::value_parser!(u64).range(1..))]
    snapshot_interval: u64,
    #[arg(short, long)]
    quiet: bool,
}

#[derive(clap::Args)]
struct SweepArgs {
    #[arg(long, default_value_t = 100)]
    runs: usize,
    #[arg(long, default_value_t = 16_384)]
    epochs: u64,
    #[arg(long, default_value_t = 64, value_parser = clap::value_parser!(u64).range(1..))]
    interval: u64,
    #[arg(long, default_value_t = 256, value_parser = even)]
    num: usize,
    #[arg(long, default_value_t = DEFAULT_MUTATION_PROB)]
    mut_rate: f64,
    /// CSV output path ('-' = stdout).
    #[arg(long, default_value = "-")]
    out: PathBuf,
    /// Substrate: bff (default) or subleq.
    #[arg(long, default_value = "bff")]
    backend: String,
}

#[derive(clap::Args)]
struct SelfRepArgs {
    #[arg(long, default_value_t = 0)]
    seed: u64,
    #[arg(long, default_value_t = 16 * 1024, value_parser = even)]
    num: usize,
    /// Epoch to evaluate (soup is replayed deterministically up to it).
    #[arg(long, default_value_t = 2_400)]
    epoch: u64,
    #[arg(long, default_value_t = DEFAULT_MUTATION_PROB)]
    mut_rate: f64,
    /// Print up to this many replicators (0 = all).
    #[arg(long, default_value_t = 8)]
    show: usize,
}

fn main() {
    match Cli::parse().cmd {
        Cmd::Run(a) => run(a),
        Cmd::RunSingle { program, steps } => run_single(&program, steps),
        Cmd::Sweep(a) => sweep(a),
        Cmd::Spatial(a) => spatial(a),
        Cmd::SelfRep(a) => selfrep(a),
    }
}

fn selfrep(a: SelfRepArgs) {
    use rayon::prelude::*;
    let cfg = Config {
        num_programs: a.num,
        seed: a.seed,
        mutation_prob: soup::mutation_prob_from_f64(a.mut_rate),
        step_budget: lang::STEP_BUDGET,
        trace: false,
        backend: eigenlife::soup::Backend::Bff,
    };
    let mut sim = Soup::new(cfg);
    for e in 0..a.epoch {
        sim.epoch(e);
    }
    let (soup, num, seed) = (&sim.soup, a.num, a.seed);
    // The original draws the random partners from the last epoch it ran.
    let partners = eigenlife::rng::seed_fn(seed, a.epoch.saturating_sub(1));
    let scored: Vec<(usize, u64)> = (0..num)
        .into_par_iter()
        .map(|i| (i, eigenlife::selfrep::check_self_rep(soup, i, num, partners)))
        .collect();
    let reps: Vec<(usize, u64)> = scored
        .into_iter()
        .filter(|(_, s)| *s >= eigenlife::selfrep::K_SELFREP_THRESHOLD)
        .collect();
    println!(
        "epoch {} (seed {}): {}/{} programs self-replicate (score >= {})",
        a.epoch, seed, reps.len(), num, eigenlife::selfrep::K_SELFREP_THRESHOLD
    );
    let lim = if a.show == 0 { reps.len() } else { a.show.min(reps.len()) };
    for &(i, s) in reps.iter().take(lim) {
        let tape = &soup[i * PROG_LEN..(i + 1) * PROG_LEN];
        let view = eigenlife::text::bff_view(tape).unwrap_or_default();
        println!(
            "  [{i}] score={s}  bff={view}  b64={}",
            eigenlife::text::base64(tape)
        );
    }
}

fn spatial(a: SpatialArgs) {
    let cfg = SpatialConfig {
        width: a.width,
        height: a.height,
        seed: a.seed,
        mutation_prob: soup::mutation_prob_from_f64(a.mut_rate),
        step_budget: lang::STEP_BUDGET,
        trace: a.trace,
        radius: 2,
    };
    let mut sim = SpatialSoup::new(cfg);
    let mut out = a.out.as_deref().map(open);
    if let Some(dir) = &a.snapshots {
        fs::create_dir_all(dir).expect("create snapshots dir");
    }
    let start = Instant::now();
    for epoch in 0..a.epochs {
        sim.epoch(epoch);
        let e = epoch + 1;
        if e % a.interval == 0 {
            let m = metrics::compute(&sim.soup, sim.tokens.as_deref(), e, sim.total_ops);
            if let Some(w) = out.as_mut() {
                writeln!(w, "{}", metrics::metrics_to_json(&m, sim.soup_hash())).ok();
            }
            if !a.quiet {
                eprintln!(
                    "epoch {e:>7}  h0={:.3}  he={:+.4}  brotli={}  uniq={:?}  zero={:.3}",
                    m.h0, m.higher_entropy, m.brotli_size, m.unique_tokens, m.zero_frac,
                );
            }
            if let Some(dir) = &a.snapshots {
                if e % a.snapshot_interval == 0 {
                    fs::write(dir.join(format!("{:09}.bin", e)), &sim.soup)
                        .expect("write snapshot");
                }
            }
        }
    }
    eprintln!(
        "done: {} epochs, {} ops, {:.1}s",
        a.epochs, sim.total_ops, start.elapsed().as_secs_f64()
    );
}

/// Start a fresh output file, folders included. "-" is standard output.
fn open(path: &Path) -> Box<dyn Write> {
    if path.as_os_str() == "-" {
        return Box::new(io::stdout());
    }
    let file = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::File::create(path));
    match file {
        Ok(f) => Box::new(f),
        Err(e) => {
            eprintln!("cannot write {}: {e}", path.display());
            std::process::exit(1);
        }
    }
}

/// Programs meet in pairs, so a mixed soup needs an even number of them.
fn even(s: &str) -> Result<usize, String> {
    match s.parse::<usize>() {
        Ok(n) if n > 0 && n % 2 == 0 => Ok(n),
        Ok(_) => Err("must be even and above zero".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn backend(name: &str) -> eigenlife::soup::Backend {
    match name {
        "subleq" => eigenlife::soup::Backend::RSubleq4,
        _ => eigenlife::soup::Backend::Bff,
    }
}

fn run(a: RunArgs) {
    let cfg = Config {
        num_programs: a.num,
        seed: a.seed,
        mutation_prob: soup::mutation_prob_from_f64(a.mut_rate),
        step_budget: lang::STEP_BUDGET,
        trace: a.trace,
        backend: backend(a.backend.as_str()),
    };
    let mut sim = Soup::new(cfg);
    if let Some(dir) = &a.snapshots {
        fs::create_dir_all(dir).expect("create snapshots dir");
    }

    let mut out = a.out.as_deref().map(open);

    let start = Instant::now();
    let mut last_report = Instant::now();
    for epoch in 0..a.epochs {
        let ops = sim.epoch(epoch);
        let e = epoch + 1;
        if e % a.interval == 0 {
            let m = metrics::compute(&sim.soup, sim.tokens.as_deref(), e, sim.total_ops);
            if let Some(w) = out.as_mut() {
                writeln!(w, "{}", metrics::metrics_to_json(&m, sim.soup_hash())).ok();
            }
            if !a.quiet {
                let el = last_report.elapsed().as_secs_f64();
                let mops = ops as f64 / el.max(1e-9) / 1e6;
                eprintln!(
                    "epoch {e:>7}  {mops:>9.1} MOps/s  h0={:.3}  he={:+.4}  brotli={}  uniq={:?}  zero={:.3}",
                    m.h0,
                    m.higher_entropy,
                    m.brotli_size,
                    m.unique_tokens,
                    m.zero_frac,
                );
                last_report = Instant::now();
            }
            if let Some(dir) = &a.snapshots {
                if e % a.snapshot_interval == 0 {
                    let path = dir.join(format!("{:09}.bin", e));
                    fs::write(&path, &sim.soup).expect("write snapshot");
                }
            }
        }
    }
    let el = start.elapsed().as_secs_f64();
    eprintln!(
        "done: {} epochs, {} total ops, {:.1}s ({:.1} MOps/s avg)",
        a.epochs,
        sim.total_ops,
        el,
        sim.total_ops as f64 / el / 1e6
    );
}

fn run_single(program: &str, steps: usize) {
    let parsed = lang::parse(program);
    assert!(parsed.len() <= PROG_LEN, "program longer than one tape");
    let mut tape = [0u8; 128];
    tape[..parsed.len()].copy_from_slice(&parsed);
    println!("before: {}", render(&tape));
    let ops = lang::evaluate(&mut tape, None, steps);
    println!("after:  {}", render(&tape));
    println!("ops: {ops} (budget {steps})");
}

/// Render a tape as a string: printable bytes as-is, null as '0', else '.'.
fn render(tape: &[u8]) -> String {
    tape.iter()
        .map(|&b| match b {
            0 => '0',
            b if b.is_ascii_graphic() => b as char,
            _ => '.',
        })
        .collect()
}

fn sweep(a: SweepArgs) {
    let mut sink = open(&a.out);
    writeln!(sink, "seed,takeover_epoch,final_epoch,final_higher_entropy,final_zero_frac").ok();

    let (mut born, mut lasted) = (0usize, 0usize);
    for seed in 0..a.runs {
        let cfg = Config {
            num_programs: a.num,
            seed: seed as u64,
            mutation_prob: soup::mutation_prob_from_f64(a.mut_rate),
            step_budget: lang::STEP_BUDGET,
            trace: false,
            backend: backend(a.backend.as_str()),
        };
        let mut sim = Soup::new(cfg);
        let mut takeover: Option<u64> = None;
        let mut last = metrics::Metrics::default();
        for epoch in 1..=a.epochs {
            sim.epoch(epoch - 1);
            if epoch % a.interval == 0 || epoch == a.epochs {
                last = metrics::compute(&sim.soup, None, epoch, sim.total_ops);
                if takeover.is_none() && last.alive() {
                    takeover = Some(epoch);
                }
            }
        }
        born += takeover.is_some() as usize;
        lasted += last.alive() as usize;
        writeln!(
            sink,
            "{seed},{},{},{:.4},{:.4}",
            takeover.map(|t| t.to_string()).unwrap_or_default(),
            last.epoch,
            last.higher_entropy,
            last.zero_frac
        )
        .ok();
        let fate = match (takeover, last.alive()) {
            (None, _) => "never came alive".to_string(),
            (Some(t), true) => format!("came alive by epoch {t}"),
            (Some(t), false) => format!("came alive by epoch {t}, not alive at the end"),
        };
        eprintln!("seed {seed}: {fate}");
    }
    eprintln!("came alive: {born}/{}, still alive at the end: {lasted}/{}", a.runs, a.runs);
}
