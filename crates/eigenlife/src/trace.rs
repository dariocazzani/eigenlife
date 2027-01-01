//! Tracer tokens: every byte of the soup can carry a tag saying when and where it
//! first appeared. Copies keep the tag, so lineages can be followed. The trail ends
//! where a byte travels by way of Forth's stack or a subtraction in SUBLEQ.
//!
//! Layout: `epoch:24 | position:32 | byte:8`.

use crate::TAPE;

/// The epoch of bytes that were there from the start.
pub const START: u64 = 0xFF_FFFF;

#[inline]
pub const fn token(epoch: u64, position: u64, byte: u8) -> u64 {
    (epoch << 40) | ((position & 0xFFFF_FFFF) << 8) | byte as u64
}

/// Watches bytes move while a tape runs. `()` watches nothing and costs nothing.
pub trait Tracer {
    fn copy(&mut self, to: usize, from: usize);
    /// The byte at `at` was worked out, not copied.
    fn edit(&mut self, at: usize, value: u8);
}

impl Tracer for () {
    #[inline(always)]
    fn copy(&mut self, _: usize, _: usize) {}
    #[inline(always)]
    fn edit(&mut self, _: usize, _: u8) {}
}

/// An edited byte keeps its origin, so adding one and taking it away leaves no mark.
impl Tracer for [u64; TAPE] {
    #[inline(always)]
    fn copy(&mut self, to: usize, from: usize) {
        self[to] = self[from];
    }
    #[inline(always)]
    fn edit(&mut self, at: usize, value: u8) {
        self[at] = self[at] & !0xFF | value as u64;
    }
}
