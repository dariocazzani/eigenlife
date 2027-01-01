//! Pure text helpers for genomes (no egui), shared by the CLI and the
//! dashboards.

/// Standard base64 so a genome can be copied / grep'd verbatim.
pub fn base64(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for c in data.chunks(3) {
        let (b0, b1, b2) = (c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0));
        out.push(A[(b0 >> 2) as usize] as char);
        out.push(A[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if c.len() > 1 {
            A[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            A[(b2 & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// The tape rendered with only the BFF alphabet: the op characters present, in
/// order (inert data bytes dropped). `None` if the tape has no ops at all.
pub fn bff_view(tape: &[u8]) -> Option<String> {
    const OPS: &[u8] = b"[]+-.,<>{}";
    let s: String = tape
        .iter()
        .filter(|b| OPS.contains(b))
        .map(|b| *b as char)
        .collect();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}