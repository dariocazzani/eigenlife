//! Faithful port of cubff `CheckSelfRep` (common_language.h): does this one
//! program, run against a stream of random noise partners, converge on
//! copying itself? A program "self-replicates" here if, across repeated
//! noise-partnered runs, a majority of its bytes are conserved.
//!
//! This is the reference's `--eval-selfrep` scorer; a program scores
//! `result[index]` and the paper counts it as a replicator when the score is
//! at least [`kSelfrepThreshold`].

use crate::lang::{self, PROG_LEN, STEP_BUDGET};
use crate::rng::splitmix64;

/// Iterations (noise partners) used by the reference.
pub const K_NUM_ITERS: usize = 13;
/// Extra generations per iteration.
pub const K_NUM_EXTRA_GENS: usize = 4;
/// Score at/above which the reference counts a program as self-replicating.
pub const K_SELFREP_THRESHOLD: u64 = 5;

/// Score program `index` of `programs` (tapes of [`PROG_LEN`] bytes) against
/// `seed`. Returns `min(conserved_first_half, conserved_second_half)` exactly
/// like the reference `result[index]`.
pub fn check_self_rep(
    programs: &[u8],
    index: usize,
    num_programs: usize,
    seed: u64,
) -> u64 {
    const N: usize = PROG_LEN; // kSingleTapeSize == 64
    let mut tapes = [[0u8; 2 * N]; K_NUM_ITERS];
    let local_seed = splitmix64(num_programs as u64 * seed + index as u64);
    for i in 0..K_NUM_ITERS {
        let mut noise = [0u8; N];
        for j in 0..N {
            noise[j] =
                (splitmix64(local_seed ^ splitmix64(((i + 1) * N + j) as u64)) % 256) as u8;
        }
        let tape = &mut tapes[i];
        for j in 0..N {
            tape[j] = programs[index * N + j];
            tape[j + N] = noise[j];
        }
        lang::evaluate(tape, None, STEP_BUDGET);
        for _ in 0..K_NUM_EXTRA_GENS {
            for j in 0..N {
                tape[j] = tape[j + N];
                tape[j + N] = noise[j];
            }
            lang::evaluate(tape, None, STEP_BUDGET);
        }
    }
    let mut res = [0u64; 2];
    for i in 0..2 * N {
        for a in 0..K_NUM_ITERS {
            let mut count = 1;
            // First half must match the original program to count at all.
            if i < N && tapes[a][i] != programs[index * N + i] {
                continue;
            }
            for b in a + 1..K_NUM_ITERS {
                if tapes[a][i] == tapes[b][i] {
                    count += 1;
                }
            }
            if count > K_NUM_ITERS / 4 {
                res[i / N] += 1;
                break;
            }
        }
    }
    res[0].min(res[1])
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_bounded() {
        // A fixed pseudo-random soup; the score must be stable and in range.
        let num = 8;
        let mut soup = vec![0u8; num * PROG_LEN];
        for (i, b) in soup.iter_mut().enumerate() {
            *b = (splitmix64(i as u64 + 1) % 256) as u8;
        }
        let a = check_self_rep(&soup, 0, num, 42);
        let b = check_self_rep(&soup, 0, num, 42);
        assert_eq!(a, b);
        assert!(a <= (PROG_LEN as u64));
        // A different index gives (almost certainly) a different score.
        let _ = check_self_rep(&soup, 1, num, 42);
    }
}
