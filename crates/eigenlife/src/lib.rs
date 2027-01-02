//! Eigenlife grows self-replicating programs from random bytes.
//!
//! ```
//! use eigenlife::{Config, Language, Soup, World};
//!
//! let mut soup = Soup::new(Config {
//!     world: World::Grid { width: 32, height: 16 },
//!     language: Language::named("bff_noheads_4bit").unwrap(),
//!     ..Config::default()
//! });
//! for _ in 0..10 {
//!     soup.step();
//! }
//! println!("complexity {:.2}", soup.measure().complexity);
//! ```
//!
//! Soups match the original "Computational Life" code (arXiv 2406.19108,
//! `paradigms-of-intelligence/cubff`) byte for byte; `tests/reference.rs` checks it.

mod bff;
mod forth;
mod language;
mod metrics;
pub mod rng;
pub mod selfrep;
mod soup;
mod subleq;
pub mod trace;

pub use language::{Language, Role};
pub use metrics::{Metrics, ALIVE};
pub use soup::{Config, Meeting, Soup, World, MUTATION};

/// Bytes in a program.
pub const PROGRAM: usize = 64;
/// Bytes in two joined programs.
pub const TAPE: usize = 2 * PROGRAM;
