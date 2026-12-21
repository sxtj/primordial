//! Pixel views of a universe. Rendering only reads `Universe` state, so a real-time front end can
//! call [`frame`] on whatever cadence it likes without touching the simulation.
//!
//! Each cell is a `side × side` block (side = ceil(sqrt(cell_len))); grids keep their geometry,
//! other spaces are wrapped into a near-square. Colour = what the byte is, brightness = activity,
//! white/red/cyan dots = final instruction pointer / head0 / head1 of last epoch's collisions.

use crate::config::Space;
use crate::machine::PRIMS;
use crate::metrics;
use crate::universe::Universe;
use std::io::{self, Write};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Instructions coloured by primitive, data grey, zero black.
    Bytes,
    /// Each cell is one colour: the mean colour of its instructions (so programs with a similar
    /// make-up look alike wherever their code sits), brightness = instruction density.
    /// Replicator colonies show up as lit patches on a dark pre-life background.
    Species,
    /// One flat colour per exact program (the genotype identity of `metrics::genotype_ids`), at
    /// full brightness whatever the cell did. Empty cells black, debris dark grey.
    Genotype,
}

impl std::str::FromStr for View {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "bytes" => Ok(View::Bytes),
            "species" => Ok(View::Species),
            "genotype" => Ok(View::Genotype),
            _ => Err(format!("view `{s}`: expected bytes, species or genotype")),
        }
    }
}

/// Colour of a genotype: hue, brightness and saturation all come from its identity, so a program
/// keeps its colour across frames, runs and clips.
/// shortcut: hashed colours, so two of thousands of programs can look alike; assign colours by rank if that misleads.
pub fn genotype_colour(gid: u64) -> [u8; 3] {
    let part = |shift: u32| (gid >> shift & 0xFFFF) as f64 / 65536.0;
    let (white, value) = (0.45 * part(16), 0.65 + 0.35 * part(32));
    hue(part(48)).map(|c| ((c as f64 * (1.0 - white) + 255.0 * white) * value) as u8)
}

/// Returns (width, height, RGB8 pixels).
pub fn frame(u: &Universe, view: View) -> (usize, usize, Vec<u8>) {
    let (n, l) = (u.cells(), u.config().matter.cell_len as usize);
    let side = (l as f64).sqrt().ceil() as usize;
    let cols = match u.config().space {
        Space::Grid { width, .. } => width as usize,
        _ => (n as f64).sqrt().ceil() as usize,
    };
    let (w, h) = (cols * side, n.div_ceil(cols) * side);
    let mut img = vec![0u8; w * h * 3];
    let px = |c: usize, j: usize| ((c / cols * side + j / side) * w + c % cols * side + j % side) * 3;

    // activity: idle cells dim, collided cells medium, cells that were rewritten full brightness
    let ev = u.events();
    let mut act = vec![if ev.is_empty() { 2u8 } else { 0 }; n];
    for e in ev {
        act[e.a as usize] = 1 + (e.changed[0] > 0) as u8;
        act[e.b as usize] = 1 + (e.changed[1] > 0) as u8;
    }
    // colour of every byte value, looked up once per frame
    let m = u.machine();
    let colour: [Option<[u8; 3]>; 256] = std::array::from_fn(|b| match m.class(b as u8) {
        0 => None,
        k => Some(hue((k - 1) as f64 / (PRIMS.len() - 1) as f64)),
    });
    let ids = if view == View::Genotype { metrics::genotype_ids(u) } else { Vec::new() };
    for c in 0..n {
        let cell = u.cell(c);
        let flat = ids.get(c).map(|id| match id {
            Some(g) => genotype_colour(*g),
            None => [40 * cell.iter().any(|&b| b != 0) as u8; 3],
        });
        let (mut sum, mut ops) = ([0f64; 3], 0usize);
        for rgb in cell.iter().filter_map(|&b| colour[b as usize]) {
            (0..3).for_each(|k| sum[k] += rgb[k] as f64);
            ops += 1;
        }
        let peak = sum.iter().copied().fold(1.0, f64::max);
        let density = (4.0 * ops as f64 / l as f64).min(1.0);
        let species = sum.map(|v| (v / peak * 255.0 * density) as u8);
        let gain = if flat.is_some() { 1.0 } else { [0.35, 0.7, 1.0][act[c] as usize] };
        for (j, &b) in cell.iter().enumerate() {
            let rgb = match (view, colour[b as usize]) {
                (View::Bytes, Some(rgb)) => rgb,
                (View::Bytes, None) => [(b != 0) as u8 * (20 + b / 6); 3],
                (View::Species, _) => species,
                (View::Genotype, _) => flat.unwrap_or_default(),
            };
            let p = px(c, j);
            for k in 0..3 {
                img[p + k] = (rgb[k] as f64 * gain) as u8;
            }
        }
    }
    for e in ev.iter().filter(|_| view == View::Bytes) {
        for (pos, rgb) in [(e.exec.h0, [255, 60, 60]), (e.exec.h1, [60, 220, 255]), (e.exec.ip, [255, 255, 255])] {
            let pos = pos as usize;
            if pos < 2 * l {
                let c = if pos < l { e.a } else { e.b } as usize;
                img[px(c, pos % l)..][..3].copy_from_slice(&rgb);
            }
        }
    }
    (w, h, img)
}

/// Stamp a number (e.g. the epoch) in the top-left corner, in white on a black box, at a size
/// that stays readable when the frame is scaled to video size.
pub fn stamp(img: &mut [u8], w: usize, h: usize, n: u64) {
    const DIGITS: [u16; 10] = [0x7B6F, 0x2C97, 0x73E7, 0x73CF, 0x5BC9, 0x79CF, 0x79EF, 0x7249, 0x7BEF, 0x7BCF]; // 3x5, row-major
    let text = n.to_string();
    let k = h.max(w / 2).div_ceil(180); // pixels per font pixel
    let (bw, bh) = ((text.len() * 4 + 1) * k, 7 * k);
    for y in 0..bh.min(h) {
        for x in 0..bw.min(w) {
            let (col, row) = (x / k, y / k);
            let on = col % 4 != 0 && (1..6).contains(&row) && {
                let d = (text.as_bytes()[col / 4] - b'0') as usize;
                DIGITS[d] >> (14 - ((row - 1) * 3 + col % 4 - 1)) & 1 == 1
            };
            img[(y * w + x) * 3..][..3].fill(if on { 255 } else { 0 });
        }
    }
}

/// Fully saturated colour at hue `t` in [0, 1).
fn hue(t: f64) -> [u8; 3] {
    let f = |o: f64| {
        let x = ((t + o).fract() * 6.0 - 3.0).abs() - 1.0;
        (x.clamp(0.0, 1.0) * 255.0) as u8
    };
    [f(0.0), f(2.0 / 3.0), f(1.0 / 3.0)]
}

/// Minimal PNG encoder (8-bit RGB, no filtering).
pub fn write_png(w: &mut impl Write, width: usize, height: usize, rgb: &[u8]) -> io::Result<()> {
    let mut raw = Vec::with_capacity((width * 3 + 1) * height);
    for row in rgb.chunks_exact(width * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    w.write_all(b"\x89PNG\r\n\x1a\n")?;
    for (kind, data) in [
        (b"IHDR", ihdr),
        (b"IDAT", miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6)),
        (b"IEND", Vec::new()),
    ] {
        w.write_all(&(data.len() as u32).to_be_bytes())?;
        let mut chunk = kind.to_vec();
        chunk.extend_from_slice(&data);
        w.write_all(&chunk)?;
        w.write_all(&crc32(&chunk).to_be_bytes())?;
    }
    Ok(())
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::{View, frame};
    use crate::{Universe, config::Config};

    #[test]
    fn genotype_view_is_one_colour_per_program() {
        let cfg = r#"
seed = 1
space = { kind = "well_mixed" }
matter = { cells = 4, cell_len = 64, init = "zero" }
machine = { kind = "head", ops = { h0_inc = ">", h1_dec = "{", inc = "+", copy_01 = ".", loop_start = "[", loop_end = "]" } }
time = { epochs = 1, max_steps = 64 }
"#;
        let mut u = Universe::new(Config::parse(cfg).unwrap()).unwrap();
        let cell = |s: &str| format!("{s:64}").into_bytes();
        u.set_cell(0, &cell("[{.>]    ]>.{["));
        u.set_cell(1, &cell("   [{.>]]>.{[")); // the same program, respaced
        u.set_cell(2, &cell("[{.>] +  ]>.{[")); // one stray instruction
        let (w, _, img) = frame(&u, View::Genotype);
        let px = |x: usize, y: usize| <[u8; 3]>::try_from(&img[(y * w + x) * 3..][..3]).unwrap();
        assert_eq!((px(0, 0), px(7, 7)), (px(8, 0), px(8, 0)));
        assert_ne!(px(0, 0), px(0, 8));
        assert_eq!(px(8, 8), [0; 3], "empty cells are black");
    }

    #[test]
    fn stamp_draws_digits() {
        let (w, h) = (40, 20);
        let mut img = vec![9u8; w * h * 3];
        super::stamp(&mut img, w, h, 10);
        let px = |x: usize, y: usize| img[(y * w + x) * 3];
        // "1" is 010/110/010/010/111: its top-centre pixel is lit, its top-left is not
        assert_eq!((px(2, 1), px(1, 1)), (255, 0));
        // "0" is 111/101/101/101/111: its centre pixel is dark, its corners lit
        assert_eq!((px(6, 3), px(5, 1), px(7, 5)), (0, 255, 255));
        assert_eq!(px(20, 10), 9, "outside the box is untouched");
    }

    #[test]
    fn crc32_matches_reference() {
        assert_eq!(super::crc32(b"123456789"), 0xCBF4_3926);
    }
}
