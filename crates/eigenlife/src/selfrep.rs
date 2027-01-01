//! Port of cubff's `CheckSelfRep`: does a program copy itself?
//!
//! It runs against several random partners, for several generations each. The
//! score counts the bytes of the program that keep coming back in both halves of
//! the tape.

use crate::lang::{self, PROG_LEN, STEP_BUDGET};
use crate::rng::splitmix64;

/// Iterations (noise partners) used by the reference.
pub const K_NUM_ITERS: usize = 13;
/// Extra generations per iteration.
pub const K_NUM_EXTRA_GENS: usize = 4;
/// The original calls a program a self-replicator from this score up, out of 64.
pub const K_SELFREP_THRESHOLD: u64 = 5;

/// Score program `index` of `programs` (tapes of [`PROG_LEN`] bytes). `seed`
/// picks the random partners; the original uses `seed_fn(run_seed, last_epoch)`.
pub fn check_self_rep(
    programs: &[u8],
    index: usize,
    num_programs: usize,
    seed: u64,
) -> u64 {
    const N: usize = PROG_LEN; // kSingleTapeSize == 64
    let mut tapes = [[0u8; 2 * N]; K_NUM_ITERS];
    let local_seed = splitmix64((num_programs as u64).wrapping_mul(seed).wrapping_add(index as u64));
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
