//! Our soups must match the original's byte for byte.
//!
//! The fingerprints come from the original C++ code
//! (github.com/paradigms-of-intelligence/cubff, commit f212e84), run as
//!
//!     main --lang <language> --seed <seed> --num 2048 --max_epochs 65 \
//!          --print_interval 64 --save_interval 64 --checkpoint_dir <dir>
//!
//! plus `--initial_program <REPLICATOR>` for the living soup. Each one is the
//! FNV-1a hash of the soup in `<dir>/0000000064.dat`, after its 24-byte header.
//! That file holds the soup after 65 epochs. The count of self-replicators is what
//! `--eval_selfrep --log <file>` reports for the living soup.

use eigenlife::rng::seed_fn;
use eigenlife::soup::{Backend, Config, Soup};
use eigenlife::{check_self_rep, K_SELFREP_THRESHOLD};

/// Copies itself, mirrored, onto its partner.
const REPLICATOR: &[u8; 64] = b"[{.>]++++++++++++++++++++++++++++++++++++++++++++++++++++++]>.{[";

fn grow(backend: Backend, seed: u64, planted: Option<&[u8; 64]>) -> Soup {
    let mut soup = Soup::new(Config { num_programs: 2048, seed, backend, ..Config::default() });
    if let Some(program) = planted {
        soup.soup[..64].copy_from_slice(program);
    }
    for epoch in 0..65 {
        soup.epoch(epoch);
    }
    soup
}

#[test]
fn random_bff_soup() {
    assert_eq!(grow(Backend::Bff, 10248, None).soup_hash(), 0x5877_f5e0_6635_f5ad);
}

#[test]
fn living_bff_soup() {
    let soup = grow(Backend::Bff, 22, Some(REPLICATOR));
    assert_eq!(soup.soup_hash(), 0xbc90_c48f_0586_3025);

    let replicators = (0..2048)
        .filter(|&i| check_self_rep(&soup.soup, i, 2048, seed_fn(22, 64)) >= K_SELFREP_THRESHOLD)
        .count();
    assert_eq!(replicators, 748);
}

#[test]
fn random_rsubleq4_soup() {
    assert_eq!(grow(Backend::RSubleq4, 10248, None).soup_hash(), 0x87b4_f85e_f283_a45e);
}
