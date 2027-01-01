//! What can be measured about a soup without changing it.

use std::io::Write;

use rayon::prelude::*;

use crate::Soup;

/// The paper counts a soup as alive once its complexity reaches this. Unique tokens
/// can't tell: they also halve in soups that never come alive.
pub const ALIVE: f64 = 1.0;

#[derive(Clone, Debug, Default)]
pub struct Metrics {
    /// Entropy of single bytes, in bits.
    pub entropy: f64,
    /// Size of the whole soup after compression.
    pub compressed: usize,
    /// The paper's "high-order entropy": what compression finds beyond the
    /// frequencies of single bytes, in bits per byte.
    pub complexity: f64,
    /// Share of the bytes that are 0.
    pub zeros: f64,
    /// Distinct tracer tokens, if the soup has them.
    pub unique_tokens: Option<usize>,
}

impl Metrics {
    pub fn alive(&self) -> bool {
        self.complexity >= ALIVE
    }
}

impl Soup {
    pub fn measure(&self) -> Metrics {
        let n = self.bytes.len() as f64;
        let mut counts = [0u64; 256];
        self.bytes.iter().for_each(|&b| counts[b as usize] += 1);
        let shares = counts.iter().filter(|&&c| c > 0).map(|&c| c as f64 / n);
        let entropy = -shares.map(|p| p * p.log2()).sum::<f64>();
        let compressed = compressed_size(&self.bytes);
        Metrics {
            entropy,
            compressed,
            complexity: entropy - compressed as f64 * 8.0 / n,
            zeros: counts[0] as f64 / n,
            unique_tokens: self.tokens.as_ref().map(|tokens| {
                let mut tokens = tokens.clone();
                tokens.par_sort_unstable();
                tokens.dedup();
                tokens.len()
            }),
        }
    }
}

/// Brotli with the original's settings. The sizes of this pure-Rust encoder are
/// within about 1% of those of the C one that the original uses.
fn compressed_size(data: &[u8]) -> usize {
    let mut out = Vec::new();
    let mut encoder = brotli::CompressorWriter::new(&mut out, 1 << 16, 2, 24);
    encoder
        .write_all(data)
        .and_then(|()| encoder.flush())
        .expect("writing to memory can't fail");
    drop(encoder);
    out.len()
}
