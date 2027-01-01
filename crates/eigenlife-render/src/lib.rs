//! Shared egui rendering helpers for the soup dashboards (native + web).
//! Extracted so the two front-ends cannot diverge (a hand-copy once dropped
//! the bounds check and trapped on wasm).

use eigenlife::lang::{op as bff_op, Op};

pub const LIFE: egui::Color32 = egui::Color32::from_rgb(96, 205, 120);
pub const PRELIFE: egui::Color32 = egui::Color32::from_rgb(122, 156, 196);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(140, 140, 140);

/// Byte → RGB table, mirroring cubff `InitByteColors` (this is data color,
/// not chrome: loops green, +-/., purple, <>{} pink, null red, data gray).
pub fn byte_colors() -> Vec<egui::Color32> {
    (0..=u8::MAX)
        .map(|b| {
            let (r, g, bl) = match bff_op(b) {
                Op::LoopStart | Op::LoopEnd => (0, 192, 0),
                Op::Plus | Op::Minus | Op::Copy01 | Op::Copy10 => (200, 0, 200),
                Op::Dec0 | Op::Dec1 | Op::Inc0 | Op::Inc1 => (200, 128, 220),
                Op::Null => (255, 0, 0),
                _ => {
                    let v = 192 + (b as u16 / 4) as u8;
                    (v, v, v)
                }
            };
            egui::Color32::from_rgb(r, g, bl)
        })
        .collect()
}

pub fn glyph(b: u8) -> char {
    match b {
        0 => '0',
        b if (b as char).is_ascii_graphic() => b as char,
        _ => '·',
    }
}

pub fn fnv64(t: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in t {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn hsv_rgb(h: f32, s: f32, v: f32) -> egui::Color32 {
    let i = (h * 6.0).floor() % 6.0;
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i as u32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// Shrinking blends dots and enlarging keeps them crisp.
const DOTS: egui::TextureOptions = egui::TextureOptions {
    magnification: egui::TextureFilter::Nearest,
    minification: egui::TextureFilter::Linear,
    ..egui::TextureOptions::NEAREST
};

fn upload(
    ctx: &egui::Context,
    name: &str,
    tex: &mut Option<egui::TextureHandle>,
    size: [usize; 2],
    pixels: Vec<egui::Color32>,
) {
    let img = egui::ColorImage { size, pixels };
    match tex {
        Some(t) => t.set(img, DOTS),
        None => *tex = Some(ctx.load_texture(name, img, DOTS)),
    }
}

/// Columns for a soup that has no grid of its own. Three wide by two tall suits
/// the space both apps give it.
pub fn columns(num: usize) -> usize {
    (num as f64 * 1.5).sqrt().ceil() as usize
}

/// One dot per program (paper Fig. 8), coloured by genome, so territories and
/// competing lineages stand out.
pub fn render_family(
    ctx: &egui::Context,
    name: &str,
    tex: &mut Option<egui::TextureHandle>,
    soup: &[u8],
    cols: usize,
) {
    let genomes: Vec<u64> = soup.chunks(64).map(fnv64).collect();
    let mut counts: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for &g in &genomes {
        *counts.entry(g).or_insert(0) += 1;
    }
    let mut fams: Vec<(u64, usize)> = counts.into_iter().collect();
    // Ties break on the genome, so colours don't flicker between frames.
    fams.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    fams.truncate(48);
    let colour: std::collections::HashMap<u64, egui::Color32> = fams
        .iter()
        .enumerate()
        .filter(|(_, f)| f.1 > 1)
        .map(|(r, f)| (f.0, hsv_rgb((r as f32 * 0.618_034) % 1.0, 0.62, 0.95)))
        .collect();
    let rows = genomes.len().div_ceil(cols);
    let mut pixels: Vec<egui::Color32> = genomes
        .iter()
        // Unique programs get a muted hue, so a soup before life reads as
        // confetti and not as a broken, empty screen.
        .map(|g| *colour.get(g).unwrap_or(&hsv_rgb(*g as f32 / u64::MAX as f32, 0.28, 0.42)))
        .collect();
    pixels.resize(cols * rows, egui::Color32::BLACK);
    upload(ctx, name, tex, [cols, rows], pixels);
}

/// One dot per byte. Each program is an 8x8 tile, read left to right and top to
/// bottom, as in the original's drawings.
pub fn render_grid(
    ctx: &egui::Context,
    name: &str,
    tex: &mut Option<egui::TextureHandle>,
    soup: &[u8],
    cols: usize,
    colors: &[egui::Color32],
) {
    let rows = (soup.len() / 64).div_ceil(cols);
    let width = cols * 8;
    let mut pixels = vec![egui::Color32::BLACK; width * rows * 8];
    for (p, prog) in soup.chunks(64).enumerate() {
        let corner = (p / cols) * 8 * width + (p % cols) * 8;
        for (j, &b) in prog.iter().enumerate() {
            pixels[corner + (j / 8) * width + j % 8] = colors[b as usize];
        }
    }
    upload(ctx, name, tex, [width, rows * 8], pixels);
}

/// Show a drawn soup. Zoom 1 fits it to the space available; more scrolls.
pub fn show_soup(ui: &mut egui::Ui, tex: &egui::TextureHandle, zoom: u32) {
    let (avail, size) = (ui.available_size(), tex.size_vec2());
    let fit = (avail.x / size.x).min(avail.y / size.y);
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        ui.add(egui::Image::from_texture(tex).fit_to_exact_size(size * fit * zoom as f32));
    });
}

/// A legend entry: a coloured square and what it means.
pub fn swatch(ui: &mut egui::Ui, color: egui::Color32, what: &str) {
    let (square, _) = ui.allocate_exact_size(egui::vec2(11.0, 11.0), egui::Sense::hover());
    ui.painter().rect_filled(square, 2.0, color);
    ui.label(egui::RichText::new(what).small().color(MUTED));
    ui.add_space(6.0);
}

/// Most common program (by first-8-byte key) and its copy count.
pub fn dominant_tape(soup: &[u8]) -> ([u8; 64], usize) {
    use std::collections::HashMap;
    let mut counts: HashMap<[u8; 8], usize> = HashMap::new();
    let mut tapes: HashMap<[u8; 8], [u8; 64]> = HashMap::new();
    for chunk in soup.chunks(64) {
        let mut key = [0u8; 8];
        key.copy_from_slice(&chunk[..8]);
        *counts.entry(key).or_insert(0) += 1;
        tapes.entry(key).or_insert_with(|| chunk.try_into().unwrap());
    }
    let mut best_key = [0u8; 8];
    let mut best_n = 0usize;
    for (k, &c) in counts.iter() {
        if c > best_n {
            best_n = c;
            best_key = *k;
        }
    }
    (tapes[&best_key], best_n)
}

pub use eigenlife::text::{base64, bff_view};
