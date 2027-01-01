//! Eigenlife grows self-replicating programs from random bytes.
//!
//! Mixed soups match the original "Computational Life" code (arXiv 2406.19108,
//! `paradigms-of-intelligence/cubff`) byte for byte; `tests/reference.rs` checks it.

pub mod lang;
pub mod metrics;
pub mod rng;
pub mod soup;
pub mod selfrep;
pub mod spatial;
pub mod text;
pub mod subleq;
pub mod trace;

pub use lang::{evaluate, Op, OPS, PROG_LEN, STEP_BUDGET, TAPE_LEN};
pub use metrics::Metrics;
pub use soup::{Config, Soup, DEFAULT_MUTATION_PROB};
pub use selfrep::{check_self_rep, K_SELFREP_THRESHOLD};
pub use spatial::{SpatialConfig, SpatialSoup};
pub use subleq::evaluate_subleq4;
pub use trace::pack as pack_token;
