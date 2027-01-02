#![doc = include_str!("../README.md")]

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
