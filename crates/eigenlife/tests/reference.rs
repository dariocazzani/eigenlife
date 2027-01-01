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
//! That file holds the soup after 65 epochs.

use eigenlife::soup::{Backend, Config, Soup};

/// Copies itself, mirrored, onto its partner.
const REPLICATOR: &[u8; 64] = b"[{.>]++++++++++++++++++++++++++++++++++++++++++++++++++++++]>.{[";

fn fingerprint(backend: Backend, seed: u64, planted: Option<&[u8; 64]>) -> u64 {
    let mut soup = Soup::new(Config { num_programs: 2048, seed, backend, ..Config::default() });
    if let Some(program) = planted {
        soup.soup[..64].copy_from_slice(program);
    }
    for epoch in 0..65 {
        soup.epoch(epoch);
    }
    soup.soup_hash()
}

#[test]
fn random_bff_soup() {
    assert_eq!(fingerprint(Backend::Bff, 10248, None), 0x5877_f5e0_6635_f5ad);
}

#[test]
fn living_bff_soup() {
    assert_eq!(fingerprint(Backend::Bff, 22, Some(REPLICATOR)), 0xbc90_c48f_0586_3025);
}

#[test]
fn random_rsubleq4_soup() {
    assert_eq!(fingerprint(Backend::RSubleq4, 10248, None), 0x87b4_f85e_f283_a45e);
}
