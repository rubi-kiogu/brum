//! Applied adjustments: they change the pixels now (an undo step), inside the selection if there is one.
//! Straight-alpha RGB is adjusted; alpha is left alone.

use crate::{Region, Surface};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Adjust {
    /// Both -100..100.
    BrightnessContrast { brightness: f32, contrast: f32 },
    /// Hue -180..180 degrees, saturation and lightness -100..100.
    HueSaturation { hue: f32, saturation: f32, lightness: f32 },
    /// Input black and white points (0..255) and a gamma (0.1..10; above 1 lightens).
    Levels { black: u8, white: u8, gamma: f32 },
    Invert,
}

fn rgb_to_hsl([r, g, b]: [f32; 3]) -> [f32; 3] {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if (mx - mn).abs() < 1e-6 {
        return [0.0, 0.0, l];
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [h * 60.0, s, l]
}

fn hsl_to_rgb([h, s, l]: [f32; 3]) -> [f32; 3] {
    if s <= 0.0 {
        return [l; 3];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let h = h / 360.0;
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

impl Adjust {
    fn map(&self, rgb: [u8; 3]) -> [u8; 3] {
        let q = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        let f = [f32::from(rgb[0]) / 255.0, f32::from(rgb[1]) / 255.0, f32::from(rgb[2]) / 255.0];
        match *self {
            Adjust::Invert => [255 - rgb[0], 255 - rgb[1], 255 - rgb[2]],
            Adjust::BrightnessContrast { brightness, contrast } => {
                let c = (contrast / 100.0).clamp(-1.0, 1.0);
                let k = if c >= 0.0 { 1.0 / (1.0 - c * 0.99) } else { 1.0 + c };
                let b = brightness / 100.0;
                [q((f[0] - 0.5) * k + 0.5 + b), q((f[1] - 0.5) * k + 0.5 + b), q((f[2] - 0.5) * k + 0.5 + b)]
            }
            Adjust::HueSaturation { hue, saturation, lightness } => {
                let [h, s, l] = rgb_to_hsl(f);
                let s = if saturation >= 0.0 { s + (1.0 - s) * saturation / 100.0 } else { s * (1.0 + saturation / 100.0) };
                let l = if lightness >= 0.0 { l + (1.0 - l) * lightness / 100.0 } else { l * (1.0 + lightness / 100.0) };
                let o = hsl_to_rgb([(h + hue).rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0)]);
                [q(o[0]), q(o[1]), q(o[2])]
            }
            Adjust::Levels { black, white, gamma } => {
                let (b, w) = (f32::from(black) / 255.0, f32::from(white.max(black.saturating_add(1))) / 255.0);
                let g = 1.0 / gamma.clamp(0.1, 10.0);
                let m = |v: f32| ((v - b) / (w - b)).clamp(0.0, 1.0).powf(g);
                [q(m(f[0])), q(m(f[1])), q(m(f[2]))]
            }
        }
    }
}

/// Applies `adj` to every pixel of `s` inside `region` (a soft selection edge mixes the old and new
/// colours). Pixels that were never painted are skipped. Returns the number of pixels changed.
pub fn apply(s: &mut Surface, adj: &Adjust, region: &Region) -> usize {
    let (x0, y0, x1, y1) = region.bounds(s.width(), s.height());
    let mut n = 0;
    let tiles: Vec<(u32, u32)> = s.tiles_in(x0, y0, x1, y1).collect();
    for (tx, ty) in tiles {
        if s.tile_blank(tx, ty) {
            continue;
        }
        let (ax, ay) = ((tx * crate::surface::TILE).max(x0), (ty * crate::surface::TILE).max(y0));
        let (bx, by) = (((tx + 1) * crate::surface::TILE).min(x1), ((ty + 1) * crate::surface::TILE).min(y1));
        for y in ay..by {
            for x in ax..bx {
                let p = s.get(x, y);
                let c = region.coverage(x, y);
                if p[3] == 0 || c <= 0.0 {
                    continue;
                }
                let m = adj.map([p[0], p[1], p[2]]);
                let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * c).round() as u8;
                let out = [mix(p[0], m[0]), mix(p[1], m[1]), mix(p[2], m[2]), p[3]];
                if out != p {
                    s.put(x, y, out);
                    n += 1;
                }
            }
        }
    }
    n
}
