//! Pure-Rust procedural PBR texture baking and uncompressed PNG encoding.
//!
//! Zero external image/compression dependencies, `#![forbid(unsafe_code)]`, and
//! byte-identical deterministic output for embedding directly into `.glb`
//! assets (`images` / `textures` / `baseColorTexture`).

use serde::{Deserialize, Serialize};

/// Side length in pixels of baked procedural textures (`64x64` RGBA).
pub const TEXTURE_SIZE: u32 = 64;

/// Built-in procedural surface pattern baked into a tileable `64x64` RGBA PNG.
///
/// Patterns encode high-contrast surface modulation (around neutral bright
/// values) so glTF `baseColorFactor * baseColorTexture` preserves the
/// material's declared linear color while adding crisp procedural detail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TexturePattern {
    /// Alternating checkerboard tiles.
    Checker,
    /// Running-bond masonry bricks with mortar seams.
    Bricks,
    /// Repeating banded stripes.
    Stripes,
    /// Tileable organic creature spots.
    Spots,
    /// Tileable hexagonal shell scute plates.
    ShellHex,
    /// Layered wood grain rings.
    Wood,
}

impl TexturePattern {
    /// Canonical `snake_case` identifier for hashing and diagnostics.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checker => "checker",
            Self::Bricks => "bricks",
            Self::Stripes => "stripes",
            Self::Spots => "spots",
            Self::ShellHex => "shell_hex",
            Self::Wood => "wood",
        }
    }
}

/// Bakes a `64x64` RGBA pixel buffer for `pattern`.
pub fn bake_pattern_rgba(pattern: TexturePattern) -> Vec<u8> {
    let size = TEXTURE_SIZE as usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let shade = sample_pattern(pattern, x as u32, y as u32, TEXTURE_SIZE);
            let off = (y * size + x) * 4;
            rgba[off] = shade[0];
            rgba[off + 1] = shade[1];
            rgba[off + 2] = shade[2];
            rgba[off + 3] = 255;
        }
    }
    rgba
}

/// Bakes `pattern` into a deterministic `64x64` uncompressed RGBA PNG byte stream.
pub fn bake_pattern_png(pattern: TexturePattern) -> Vec<u8> {
    let rgba = bake_pattern_rgba(pattern);
    encode_rgba_png(TEXTURE_SIZE, TEXTURE_SIZE, &rgba)
}

fn clamp_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

fn sample_pattern(pattern: TexturePattern, x: u32, y: u32, size: u32) -> [u8; 3] {
    match pattern {
        TexturePattern::Checker => {
            let cell = 8u32;
            let cx = x / cell;
            let cy = y / cell;
            let lx = x % cell;
            let ly = y % cell;
            let edge = lx == 0 || ly == 0;
            let base = if (cx + cy).is_multiple_of(2) {
                248.0
            } else {
                168.0
            };
            let v = if edge { base - 12.0 } else { base };
            let b = clamp_u8(v);
            [b, b, b]
        }
        TexturePattern::Bricks => {
            let brick_w = 16u32;
            let brick_h = 8u32;
            let row = y / brick_h;
            let ly = y % brick_h;
            let x_shifted = (x + if row.is_multiple_of(2) {
                0
            } else {
                brick_w / 2
            }) % size;
            let col = x_shifted / brick_w;
            let lx = x_shifted % brick_w;
            if ly == 0 || lx == 0 {
                // Mortar line.
                [152, 150, 146]
            } else {
                // Subtle deterministic shade variation per brick.
                let hash = ((row.wrapping_mul(37) ^ col.wrapping_mul(91)).wrapping_mul(17)) & 31;
                let base = 216.0 + hash as f32;
                let bevel = if ly == 1 || lx == 1 { 8.0 } else { 0.0 };
                let r = clamp_u8(base + bevel);
                let g = clamp_u8(base - 4.0 + bevel);
                let b = clamp_u8(base - 8.0 + bevel);
                [r, g, b]
            }
        }
        TexturePattern::Stripes => {
            let phase = ((x + y) % 16) as f32 / 16.0;
            let wave = (phase * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let v = clamp_u8(168.0 + wave * 84.0);
            [v, v, v]
        }
        TexturePattern::Spots => {
            // Deterministic tileable spots on a 64x64 torus.
            const SPOTS: [(f32, f32, f32); 7] = [
                (12.0, 14.0, 7.5),
                (36.0, 10.0, 6.0),
                (54.0, 22.0, 7.0),
                (24.0, 34.0, 8.5),
                (48.0, 44.0, 6.5),
                (10.0, 52.0, 6.0),
                (34.0, 56.0, 5.5),
            ];
            let s = size as f32;
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let mut min_ratio = f32::INFINITY;
            for &(cx, cy, r) in &SPOTS {
                let mut dx = (fx - cx).abs();
                let mut dy = (fy - cy).abs();
                if dx > s * 0.5 {
                    dx = s - dx;
                }
                if dy > s * 0.5 {
                    dy = s - dy;
                }
                let dist = (dx * dx + dy * dy).sqrt();
                min_ratio = min_ratio.min(dist / r);
            }
            let t = ((min_ratio - 0.85) / 0.25).clamp(0.0, 1.0);
            let v = clamp_u8(142.0 + t * 108.0);
            [v, v, v]
        }
        TexturePattern::ShellHex => {
            // Tileable hexagonal scute grid (4 columns x 4 rows on 64x64).
            let s = size as f32;
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let cols = 4u32;
            let rows = 4u32;
            let dx_step = s / cols as f32; // 16.0
            let dy_step = s / rows as f32; // 16.0
            let mut d1 = f32::INFINITY;
            let mut d2 = f32::INFINITY;
            for r in 0..rows {
                for c in 0..cols {
                    let cx = (c as f32 + if r.is_multiple_of(2) { 0.25 } else { 0.75 }) * dx_step;
                    let cy = (r as f32 + 0.5) * dy_step;
                    let mut dx = (fx - cx).abs();
                    let mut dy = (fy - cy).abs();
                    if dx > s * 0.5 {
                        dx = s - dx;
                    }
                    if dy > s * 0.5 {
                        dy = s - dy;
                    }
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < d1 {
                        d2 = d1;
                        d1 = d;
                    } else if d < d2 {
                        d2 = d;
                    }
                }
            }
            let border = (d2 - d1).clamp(0.0, 2.5) / 2.5;
            let dome = (1.0 - (d1 / (dx_step * 0.65)).clamp(0.0, 1.0)) * 20.0;
            let v = clamp_u8(130.0 + border * 105.0 + dome);
            [v, clamp_u8(v as f32 * 0.99), clamp_u8(v as f32 * 0.96)]
        }
        TexturePattern::Wood => {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let warp = (v * std::f32::consts::TAU * 2.0).sin() * 0.08
                + (v * std::f32::consts::TAU * 5.0).cos() * 0.03;
            let rings = ((u + warp) * std::f32::consts::TAU * 6.0).sin() * 0.5 + 0.5;
            let fine = ((u * 24.0 + v * 4.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let shade = 178.0 + rings * 58.0 + fine * 14.0;
            [
                clamp_u8(shade),
                clamp_u8(shade * 0.96),
                clamp_u8(shade * 0.90),
            ]
        }
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust uncompressed PNG encoder (zlib store blocks + CRC32 + Adler32)
// ---------------------------------------------------------------------------

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// Encodes an RGBA8 image (`width * height * 4` bytes) into a valid,
/// uncompressed, byte-deterministic PNG byte stream.
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row_bytes = (width as usize) * 4;
    debug_assert_eq!(rgba.len(), row_bytes * height as usize);

    // Build filtered scanlines (filter type 0 = None per row).
    let raw_len = (1 + row_bytes) * height as usize;
    let mut raw = Vec::with_capacity(raw_len);
    for y in 0..height as usize {
        raw.push(0u8);
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    // Wrap raw scanlines in a valid zlib stream using uncompressed DEFLATE store blocks.
    let zlib = encode_zlib_store(&raw);

    let mut out = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    out.extend_from_slice(&PNG_SIGNATURE);

    // IHDR chunk.
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type: RGBA
    ihdr[10] = 0; // compression: deflate
    ihdr[11] = 0; // filter: adaptive
    ihdr[12] = 0; // interlace: none
    write_png_chunk(&mut out, b"IHDR", &ihdr);

    // IDAT chunk.
    write_png_chunk(&mut out, b"IDAT", &zlib);

    // IEND chunk.
    write_png_chunk(&mut out, b"IEND", &[]);

    out
}

fn encode_zlib_store(data: &[u8]) -> Vec<u8> {
    const MAX_BLOCK: usize = 65_535;
    let blocks = data.len().div_ceil(MAX_BLOCK).max(1);
    let mut out = Vec::with_capacity(2 + data.len() + blocks * 5 + 4);
    // Zlib header: CMF=0x78 (deflate, 32K window), FLG=0x01 (no dict, FCHECK ok).
    out.push(0x78);
    out.push(0x01);

    if data.is_empty() {
        out.push(0x01); // BFINAL=1, BTYPE=00
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let mut offset = 0usize;
        while offset < data.len() {
            let end = (offset + MAX_BLOCK).min(data.len());
            let chunk = &data[offset..end];
            let is_final = end == data.len();
            out.push(u8::from(is_final));
            let len = chunk.len() as u16;
            let nlen = !len;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&nlen.to_le_bytes());
            out.extend_from_slice(chunk);
            offset = end;
        }
    }

    let checksum = adler32(data);
    out.extend_from_slice(&checksum.to_be_bytes());
    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_two(chunk_type, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Computes IEEE 802.3 CRC-32 over two concatenated slices.
pub(crate) fn crc32_two(head: &[u8], body: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in head.iter().chain(body.iter()) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Computes RFC 1950 Adler-32 checksum.
pub(crate) fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in data {
        s1 = (s1 + u32::from(b)) % MOD;
        s2 = (s2 + s1) % MOD;
    }
    (s2 << 16) | s1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_and_adler32_match_known_vectors() {
        assert_eq!(crc32_two(b"123456789", b""), 0xCBF4_3926);
        assert_eq!(crc32_two(b"IEND", b""), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn baked_pngs_are_valid_deterministic_and_distinct() {
        let all = [
            TexturePattern::Checker,
            TexturePattern::Bricks,
            TexturePattern::Stripes,
            TexturePattern::Spots,
            TexturePattern::ShellHex,
            TexturePattern::Wood,
        ];
        let mut outputs = Vec::new();
        for pat in all {
            let a = bake_pattern_png(pat);
            let b = bake_pattern_png(pat);
            assert_eq!(a, b, "{pat:?} not deterministic");
            assert_eq!(&a[0..8], &PNG_SIGNATURE);
            // IHDR length = 13, type = "IHDR", width = 64, height = 64.
            assert_eq!(u32::from_be_bytes([a[8], a[9], a[10], a[11]]), 13);
            assert_eq!(&a[12..16], b"IHDR");
            assert_eq!(u32::from_be_bytes([a[16], a[17], a[18], a[19]]), 64);
            assert_eq!(u32::from_be_bytes([a[20], a[21], a[22], a[23]]), 64);
            // Ends with empty IEND chunk + CRC.
            assert_eq!(
                &a[a.len() - 12..a.len() - 4],
                &[0, 0, 0, 0, b'I', b'E', b'N', b'D']
            );
            assert_eq!(
                u32::from_be_bytes([
                    a[a.len() - 4],
                    a[a.len() - 3],
                    a[a.len() - 2],
                    a[a.len() - 1]
                ]),
                0xAE42_6082
            );
            outputs.push(a);
        }
        // Every pattern produces a distinct PNG.
        for i in 0..outputs.len() {
            for j in (i + 1)..outputs.len() {
                assert_ne!(outputs[i], outputs[j], "patterns {i} and {j} collided");
            }
        }
    }
}
