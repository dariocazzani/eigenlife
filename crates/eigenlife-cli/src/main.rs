//! `eigenlife`: grow, sweep and inspect soups of programs.

use std::fmt::Display;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Args, Parser, Subcommand};

use eigenlife::trace::Tokens;
use eigenlife::{Config, Language, Metrics, Soup, World, MUTATION, PROGRAM, TAPE};

#[derive(Parser)]
#[command(
    name = "eigenlife",
    about = "Grow self-replicating programs from random bytes"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Grow one soup and measure it as it goes.
    Run(Run),
    /// Grow many soups, and count how many come alive and how many last.
    Sweep(Sweep),
    /// Grow a soup, then test which of its programs copy themselves.
    SelfRep(SelfRep),
    /// Run a single program next to an empty one, and show what it does.
    RunSingle {
        /// The program as numbers, such as "9 16 -3". BFF also takes symbols, such as
        /// "[[{.>]-]", with 0 for a zero byte and _ for one that does nothing.
        #[arg(allow_hyphen_values = true)]
        program: String,
        #[arg(long, default_value = "bff_noheads", value_parser = language)]
        lang: Language,
        #[arg(long, default_value_t = 8192)]
        steps: u32,
    },
    /// List the built-in languages.
    Languages,
}

/// What makes a universe, apart from its seed.
#[derive(Args)]
struct Universe {
    /// A built-in language (see `eigenlife languages`) or a file with your own.
    #[arg(long, default_value = "bff_noheads", value_parser = language)]
    lang: Language,
    /// How many programs, if any two can meet.
    #[arg(long, default_value_t = 1 << 17)]
    num: usize,
    /// Put the programs on a grid, such as 240x135, where only neighbours meet.
    #[arg(long, value_parser = grid, conflicts_with = "num")]
    grid: Option<World>,
    /// The chance that a byte mutates, per epoch.
    #[arg(long, default_value_t = MUTATION, value_parser = chance)]
    mut_rate: f64,
}

impl Universe {
    fn soup(&self, seed: u64) -> Soup {
        let world = self.grid.unwrap_or(World::Mixed { programs: self.num });
        if world.programs() == 0 || world.programs() % 2 == 1 {
            fail("programs meet in pairs, so there must be an even number of them");
        }
        let language = self.lang.clone();
        Soup::new(Config {
            world,
            language,
            seed,
            mutation: self.mut_rate,
            ..Config::default()
        })
    }
}

#[derive(Args)]
struct Run {
    #[command(flatten)]
    universe: Universe,
    #[arg(long, default_value_t = 0)]
    seed: u64,
    #[arg(long, default_value_t = 16_384)]
    epochs: u64,
    /// Measure every this many epochs.
    #[arg(long, default_value_t = 64, value_parser = clap::value_parser!(u64).range(1..))]
    interval: u64,
    /// Write one JSON line per measurement to this file ("-" for the screen).
    #[arg(long)]
    out: Option<PathBuf>,
    /// Follow bytes as they are copied, and count how many are left if all copies of a
    /// byte count as one. Forth's stack and SUBLEQ's subtractions end the trail.
    #[arg(long)]
    trace: bool,
    /// Save the soup to this folder now and then: all programs, 64 bytes each.
    #[arg(long)]
    snapshots: Option<PathBuf>,
    #[arg(long, default_value_t = 1024, value_parser = clap::value_parser!(u64).range(1..))]
    snapshot_interval: u64,
    /// Only print a summary at the end.
    #[arg(short, long)]
    quiet: bool,
}

#[derive(Args)]
struct Sweep {
    #[command(flatten)]
    universe: Universe,
    /// How many soups, with seeds from 0 up.
    #[arg(long, default_value_t = 100)]
    runs: u64,
    #[arg(long, default_value_t = 16_384)]
    epochs: u64,
    /// Measure every this many epochs.
    #[arg(long, default_value_t = 64, value_parser = clap::value_parser!(u64).range(1..))]
    interval: u64,
    /// Write the results to this CSV file ("-" for the screen).
    #[arg(long, default_value = "-")]
    out: PathBuf,
}

#[derive(Args)]
struct SelfRep {
    #[command(flatten)]
    universe: Universe,
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// Test the soup after this many epochs.
    #[arg(long, default_value_t = 2_400)]
    epoch: u64,
    /// Show at most this many replicators (0 for all).
    #[arg(long, default_value_t = 8)]
    show: usize,
}

fn main() {
    match Cli::parse().command {
        Command::Run(a) => run(a),
        Command::Sweep(a) => sweep(a),
        Command::SelfRep(a) => self_rep(a),
        Command::RunSingle {
            program,
            lang,
            steps,
        } => run_single(&program, &lang, steps),
        Command::Languages => {
            for name in Language::names() {
                let language = Language::named(name).unwrap();
                say(format!("{name:<20}{}. {}", language.title, language.about));
            }
        }
    }
}

fn run(a: Run) {
    let mut soup = a.universe.soup(a.seed);
    let mut tokens = a.trace.then(|| Tokens::new(&soup));
    let mut out = a.out.as_deref().map(open);
    if let Some(dir) = &a.snapshots {
        fs::create_dir_all(dir)
            .unwrap_or_else(|e| fail(format!("cannot write {}: {e}", dir.display())));
    }
    let start = Instant::now();
    let (mut last, mut last_ops) = (start, 0);
    while soup.epoch < a.epochs {
        match &mut tokens {
            Some(tokens) => tokens.step(&mut soup),
            None => soup.step(),
        }
        let epoch = soup.epoch;
        if epoch.is_multiple_of(a.interval) && (out.is_some() || !a.quiet) {
            let m = soup.measure();
            let origins = tokens.as_ref().map(Tokens::unique);
            if let Some(out) = &mut out {
                put(out, json(&soup, &m, origins));
            }
            if !a.quiet {
                let speed = (soup.ops - last_ops) as f64 / last.elapsed().as_secs_f64() / 1e6;
                note(format!(
                    "epoch {epoch:>7}  complexity {:>6.3}  zeros {:>5.1}%{}  {speed:>7.0} M instructions/s",
                    m.complexity,
                    m.zeros * 100.0,
                    origins.map_or(String::new(), |n| format!("  tokens {n}")),
                ));
                (last, last_ops) = (Instant::now(), soup.ops);
            }
        }
        if let Some(dir) = a
            .snapshots
            .as_ref()
            .filter(|_| epoch.is_multiple_of(a.snapshot_interval))
        {
            let path = dir.join(format!("{epoch:09}.bin"));
            fs::write(&path, soup.programs.as_flattened())
                .unwrap_or_else(|e| fail(format!("cannot write {}: {e}", path.display())));
        }
    }
    note(format!(
        "done: {} epochs, {} instructions, {:.1}s",
        soup.epoch,
        soup.ops,
        start.elapsed().as_secs_f64()
    ));
}

/// The names the original's logs use, so results can be compared.
fn json(soup: &Soup, m: &Metrics, origins: Option<usize>) -> String {
    let bits = m.compressed as f64 * 8.0 / (soup.programs.len() * PROGRAM) as f64;
    format!(
        "{{\"epoch\":{},\"brotli_size\":{},\"brotli_bpb\":{bits:.6},\"h0\":{:.6},\"higher_entropy\":{:.6},\
         \"zero_frac\":{:.6},\"unique_tokens\":{},\"ops\":{},\"soup_hash\":{}}}",
        soup.epoch,
        m.compressed,
        m.entropy,
        m.complexity,
        m.zeros,
        origins.map_or("null".into(), |n| n.to_string()),
        soup.ops,
        soup.fingerprint(),
    )
}

fn sweep(a: Sweep) {
    let mut out = open(&a.out);
    put(
        &mut out,
        "seed,takeover_epoch,final_epoch,final_higher_entropy,final_zero_frac",
    );
    let (mut born, mut lasted) = (0, 0);
    for seed in 0..a.runs {
        let mut soup = a.universe.soup(seed);
        let mut takeover = None;
        let mut last = Metrics::default();
        while soup.epoch < a.epochs {
            soup.step();
            if soup.epoch.is_multiple_of(a.interval) || soup.epoch == a.epochs {
                last = soup.measure();
                if last.alive() {
                    takeover.get_or_insert(soup.epoch);
                }
            }
        }
        born += takeover.is_some() as u64;
        lasted += last.alive() as u64;
        let epoch = takeover.map_or(String::new(), |t| t.to_string());
        let end = format!("{},{:.4},{:.4}", soup.epoch, last.complexity, last.zeros);
        put(&mut out, format!("{seed},{epoch},{end}"));
        let fate = match (takeover, last.alive()) {
            (None, _) => "never came alive".to_string(),
            (Some(t), true) => format!("came alive by epoch {t}"),
            (Some(t), false) => format!("came alive by epoch {t}, not alive at the end"),
        };
        note(format!("seed {seed}: {fate}"));
    }
    note(format!(
        "came alive: {born}/{}, still alive at the end: {lasted}/{}",
        a.runs, a.runs
    ));
}

fn self_rep(a: SelfRep) {
    let mut soup = a.universe.soup(a.seed);
    while soup.epoch < a.epoch {
        soup.step();
    }
    let Config {
        language, steps, ..
    } = &soup.config;
    let n = soup.programs.len();
    let found = soup.replicators(|tape| language.run(tape, *steps));
    say(format!(
        "epoch {} (seed {}): {} of {n} programs copy themselves",
        a.epoch,
        a.seed,
        found.len()
    ));
    for &(i, score) in found.iter().take(if a.show == 0 { n } else { a.show }) {
        let program = &soup.programs[i];
        let code: String = program.iter().filter_map(|&b| language.symbol(b)).collect();
        say(format!(
            "  [{i}] score {score}  {code}\n    {}",
            Language::numbers(program)
        ));
    }
}

fn run_single(program: &str, language: &Language, steps: u32) {
    let program = language.parse(program).unwrap_or_else(|e| fail(e));
    let mut tape = [0; TAPE];
    tape[..program.len()].copy_from_slice(&program);
    let show = |tape: &[u8]| {
        tape.chunks(PROGRAM)
            .map(|half| language.text(half))
            .collect::<Vec<_>>()
            .join(" | ")
    };
    say(format!("before: {}", show(&tape)));
    let ran = language.run(&mut tape, steps);
    say(format!("after:  {}", show(&tape)));
    say(format!("{ran} instructions ran"));
}

fn language(text: &str) -> Result<Language, String> {
    if let Some(language) = Language::named(text) {
        return Ok(language);
    }
    match fs::read_to_string(text) {
        Ok(file) => Language::from_text(&file),
        Err(e) if e.kind() == ErrorKind::NotFound => Err("no built-in language or file has this name; `eigenlife languages` lists the built-in ones".into()),
        Err(e) => Err(format!("cannot read it: {e}")),
    }
}

fn grid(text: &str) -> Result<World, String> {
    let (w, h) = text
        .split_once('x')
        .ok_or("write it as WIDTHxHEIGHT, such as 240x135")?;
    let size = |s: &str| s.parse().map_err(|_| format!("\"{s}\" is not a number"));
    Ok(World::Grid {
        width: size(w)?,
        height: size(h)?,
    })
}

fn chance(text: &str) -> Result<f64, String> {
    text.parse()
        .ok()
        .filter(|p| (0.0..=1.0).contains(p))
        .ok_or("must be between 0 and 1".into())
}

/// Start a fresh output file, folders included. "-" is the screen.
fn open(path: &Path) -> Box<dyn Write> {
    if path.as_os_str() == "-" {
        return Box::new(io::stdout());
    }
    let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
    match folder.and_then(|()| fs::File::create(path)) {
        Ok(file) => Box::new(file),
        Err(e) => fail(format!("cannot write {}: {e}", path.display())),
    }
}

fn say(line: impl Display) {
    put(&mut io::stdout(), line);
}

/// How it's going, apart from the results. If nobody reads this, the run goes on.
fn note(line: impl Display) {
    writeln!(io::stderr(), "{line}").ok();
}

/// Write a line, and stop quietly if nobody reads any further, as in `| head`.
fn put(out: &mut dyn Write, line: impl Display) {
    match writeln!(out, "{line}") {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::BrokenPipe => std::process::exit(0),
        Err(e) => fail(format!("cannot write the results: {e}")),
    }
}

fn fail(why: impl Display) -> ! {
    writeln!(io::stderr(), "{why}").ok();
    std::process::exit(1);
}
