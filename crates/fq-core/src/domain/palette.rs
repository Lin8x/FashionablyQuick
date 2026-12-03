//! Primary and secondary colors from an isolated (background-removed) photo.
//!
//! Ported from the 0.1.0 app's `apps/api/palette.js` (method `foreground-Lab-clusters-v1`).
//! Only opaque foreground pixels whose four neighbors are also opaque are sampled, so the
//! background and soft cutout edges never count as garment color. Lighting variations merge into
//! perceptual clusters (CIELAB, delta-E 1976); a secondary needs at least 2.5% of the foreground
//! and a clear difference from the primary, so single-color pieces get no secondary.

use serde::Serialize;

/// CIELAB (D65) from 8-bit sRGB.
pub fn lab(rgb: [f64; 3]) -> [f64; 3] {
    let lin = rgb.map(|v| {
        let v = v / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let [r, g, b] = lin;
    let f = |t: f64| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047);
    let y = f(0.2126729 * r + 0.7151522 * g + 0.072175 * b);
    let z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

fn delta_e(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// One estimated color.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PaletteColor {
    /// `#rrggbb`.
    pub hex: String,
    /// Share of the sampled foreground, rounded to 0.001.
    pub proportion: f64,
}

/// The estimated palette of a garment.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    /// Largest color area.
    pub primary: PaletteColor,
    /// A distinct, prominent second color, if there is one.
    pub secondary: Option<PaletteColor>,
    /// Method ID.
    pub method: &'static str,
    /// Pixels sampled.
    pub sampled_pixels: usize,
}

/// Why no palette could be estimated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PaletteError {
    /// The buffer isn't `width * height * 4` bytes.
    #[error("the pixel buffer doesn't match the image size")]
    BadBuffer,
    /// Too little opaque foreground (for example, background removal hasn't run).
    #[error("not enough opaque foreground pixels to estimate colors")]
    NoForeground,
}

struct Cluster {
    rgb: [f64; 3],
    n: usize,
    lab: [f64; 3],
}

/// Estimates the palette from straight (non-premultiplied) RGBA pixels.
pub fn palette_from_pixels(
    bytes: &[u8],
    width: usize,
    height: usize,
) -> Result<Palette, PaletteError> {
    if bytes.len()
        != width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(4))
            .ok_or(PaletteError::BadBuffer)?
    {
        return Err(PaletteError::BadBuffer);
    }
    // Bins of 16 levels per channel, in first-seen order (matches the 0.1.0 Map iteration).
    let mut order: Vec<u32> = Vec::new();
    let mut bins: std::collections::HashMap<u32, ([f64; 3], usize)> =
        std::collections::HashMap::new();
    let mut total = 0usize;
    let opaque = |p: usize| bytes[p + 3] >= 245;
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let p = (y * width + x) * 4;
            if !opaque(p)
                || !opaque(p - 4)
                || !opaque(p + 4)
                || !opaque(p - width * 4)
                || !opaque(p + width * 4)
            {
                continue;
            }
            let rgb = [bytes[p], bytes[p + 1], bytes[p + 2]];
            let key = (u32::from(rgb[0] >> 4) << 8)
                | (u32::from(rgb[1] >> 4) << 4)
                | u32::from(rgb[2] >> 4);
            let bin = bins.entry(key).or_insert_with(|| {
                order.push(key);
                ([0.0; 3], 0)
            });
            for i in 0..3 {
                bin.0[i] += f64::from(rgb[i]);
            }
            bin.1 += 1;
            total += 1;
        }
    }
    if total == 0 {
        return Err(PaletteError::NoForeground);
    }
    let mut samples: Vec<([f64; 3], usize)> = order
        .iter()
        .map(|k| {
            let (sum, n) = bins[k];
            (sum.map(|v| v / n as f64), n)
        })
        .collect();
    samples.sort_by_key(|s| std::cmp::Reverse(s.1));
    let mut clusters: Vec<Cluster> = Vec::new();
    // Merge lighting variations into prominent perceptual clusters, not separate swatches.
    for (rgb, n) in samples {
        let color = lab(rgb);
        let mut nearest: Option<usize> = None;
        let mut best = f64::INFINITY;
        for (i, c) in clusters.iter().enumerate() {
            let d = delta_e(&color, &c.lab);
            if d < best {
                best = d;
                nearest = Some(i);
            }
        }
        match nearest {
            Some(i) if best < 18.0 => {
                let c = &mut clusters[i];
                let m = c.n + n;
                for k in 0..3 {
                    c.rgb[k] = (c.rgb[k] * c.n as f64 + rgb[k] * n as f64) / m as f64;
                }
                c.n = m;
                c.lab = lab(c.rgb);
            }
            _ if clusters.len() < 48 => clusters.push(Cluster { rgb, n, lab: color }),
            _ => {}
        }
    }
    clusters.sort_by_key(|c| std::cmp::Reverse(c.n));
    let primary = &clusters[0];
    // Clusters are sorted by size (stable), so the first that qualifies is the largest.
    let secondary = clusters[1..]
        .iter()
        .find(|c| c.n as f64 / total as f64 >= 0.025 && delta_e(&primary.lab, &c.lab) >= 25.0);
    let swatch = |c: &Cluster| PaletteColor {
        hex: format!(
            "#{:02x}{:02x}{:02x}",
            c.rgb[0].round() as u8,
            c.rgb[1].round() as u8,
            c.rgb[2].round() as u8
        ),
        proportion: ((c.n as f64 / total as f64) * 1000.0).round() / 1000.0,
    };
    Ok(Palette {
        primary: swatch(primary),
        secondary: secondary.map(swatch),
        method: "foreground-Lab-clusters-v1",
        sampled_pixels: total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(f: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let mut d = vec![0u8; 40 * 40 * 4];
        for y in 0..40 {
            for x in 0..40 {
                d[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4].copy_from_slice(&f(x, y));
            }
        }
        d
    }

    fn rgb(hex: &str) -> [u8; 3] {
        [1, 3, 5].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
    }

    // Ported from tests/app.test.js: "perceptual palette ignores transparent RGB and merges white shade variations".
    #[test]
    fn ignores_transparent_rgb_and_merges_white_shades() {
        let image = pixels(|x, y| {
            if x < 5 || y < 5 || x >= 35 || y >= 35 {
                [0, 255, 0, 0]
            } else if x < 27 {
                let v = if (x + y) % 2 == 1 { 250 } else { 235 };
                [v, v, v, 255]
            } else {
                [210, 25, 35, 255]
            }
        });
        let p = palette_from_pixels(&image, 40, 40).unwrap();
        assert!(rgb(&p.primary.hex).iter().all(|v| *v > 225), "{p:?}");
        let s = rgb(&p.secondary.as_ref().unwrap().hex);
        assert!(s[0] > 180 && s[1] < 60 && s[2] < 60, "{p:?}");
        let whites = palette_from_pixels(
            &pixels(|x, y| {
                let v = if (x + y) % 2 == 1 { 255 } else { 238 };
                [v, v, v, 255]
            }),
            40,
            40,
        )
        .unwrap();
        assert_eq!(whites.secondary, None);
        assert_eq!(
            palette_from_pixels(&pixels(|_, _| [255, 0, 255, 0]), 40, 40),
            Err(PaletteError::NoForeground)
        );
    }

    #[test]
    fn rejects_mismatched_buffers() {
        assert_eq!(
            palette_from_pixels(&[0; 10], 40, 40),
            Err(PaletteError::BadBuffer)
        );
        assert_eq!(
            palette_from_pixels(&[], 0, 0),
            Err(PaletteError::NoForeground)
        );
    }

    #[test]
    fn lab_reference_points() {
        let w = lab([255.0, 255.0, 255.0]);
        assert!(
            (w[0] - 100.0).abs() < 0.01 && w[1].abs() < 0.01 && w[2].abs() < 0.01,
            "{w:?}"
        );
        let k = lab([0.0, 0.0, 0.0]);
        assert!(k[0].abs() < 1e-9);
    }
}
