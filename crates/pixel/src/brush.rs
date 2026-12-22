//! The round brush. A stroke is built into one coverage mask first (the strongest dab at each pixel), then
//! laid on the surface once with the stroke's opacity: dabs that overlap inside one stroke do not pile up,
//! as in a real brush.

use crate::{Region, Surface};

#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    /// 0..1, scales the size.
    pub pressure: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Brush {
    /// Diameter in pixels.
    pub size: f32,
    /// 0 (soft) to 1 (hard edge).
    pub hardness: f32,
    /// 0..1, the whole stroke's strength.
    pub opacity: f32,
    pub rgb: [u8; 3],
    pub erase: bool,
}

fn falloff(d: f32, r: f32, hardness: f32) -> f32 {
    if r <= 0.0 {
        return 0.0;
    }
    let t = d / r;
    let core = hardness.clamp(0.0, 0.99);
    if t <= core {
        return 1.0;
    }
    if hardness >= 0.99 {
        // A hard edge, one pixel soft.
        return ((r - d) + 0.5).clamp(0.0, 1.0);
    }
    let k = ((t - core) / (1.0 - core)).clamp(0.0, 1.0);
    let s = 1.0 - k;
    s * s * (3.0 - 2.0 * s)
}

/// Paints the stroke through `dabs` (taken in order, joined by straight lines). Returns the pixel box that
/// changed (x0, y0, x1, y1), or `None` when nothing did.
pub fn stroke(s: &mut Surface, dabs: &[Dab], b: &Brush, region: &Region) -> Option<(u32, u32, u32, u32)> {
    if dabs.is_empty() {
        return None;
    }
    let max_r = b.size.max(1.0) / 2.0 + 1.0;
    let (mut bx0, mut by0, mut bx1, mut by1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for d in dabs {
        bx0 = bx0.min(d.x - max_r);
        by0 = by0.min(d.y - max_r);
        bx1 = bx1.max(d.x + max_r);
        by1 = by1.max(d.y + max_r);
    }
    let (rx0, ry0, rx1, ry1) = region.bounds(s.width(), s.height());
    let x0 = (bx0.floor().max(0.0) as u32).max(rx0);
    let y0 = (by0.floor().max(0.0) as u32).max(ry0);
    let x1 = (bx1.ceil().max(0.0) as u32).min(rx1);
    let y1 = (by1.ceil().max(0.0) as u32).min(ry1);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (mw, mh) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut mask = vec![0.0f32; mw * mh];
    let mut stamp = |cx: f32, cy: f32, pressure: f32| {
        let r = (b.size * pressure.clamp(0.05, 1.0)).max(1.0) / 2.0;
        let (sx0, sx1) = (((cx - r - 1.0).floor().max(x0 as f32)) as u32, ((cx + r + 1.0).ceil().min(x1 as f32)) as u32);
        let (sy0, sy1) = (((cy - r - 1.0).floor().max(y0 as f32)) as u32, ((cy + r + 1.0).ceil().min(y1 as f32)) as u32);
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let a = falloff((dx * dx + dy * dy).sqrt(), r, b.hardness);
                if a > 0.0 {
                    let m = &mut mask[(y - y0) as usize * mw + (x - x0) as usize];
                    if a > *m {
                        *m = a;
                    }
                }
            }
        }
    };
    let spacing = (b.size * 0.12).max(0.75);
    let mut last = dabs[0];
    stamp(last.x, last.y, last.pressure);
    for d in &dabs[1..] {
        let (dx, dy) = (d.x - last.x, d.y - last.y);
        let len = (dx * dx + dy * dy).sqrt();
        let n = (len / spacing).floor() as u32;
        for i in 1..=n {
            let t = (i as f32 * spacing) / len;
            stamp(last.x + dx * t, last.y + dy * t, last.pressure + (d.pressure - last.pressure) * t);
        }
        if n > 0 {
            let t = (n as f32 * spacing) / len;
            last = Dab { x: last.x + dx * t, y: last.y + dy * t, pressure: last.pressure + (d.pressure - last.pressure) * t };
        }
        if len < spacing && n == 0 {
            // A step shorter than one spacing: the next one measures from here.
            last = *d;
            stamp(d.x, d.y, d.pressure);
        }
    }
    let strength = b.opacity.clamp(0.0, 1.0);
    for y in y0..y1 {
        for x in x0..x1 {
            let m = mask[(y - y0) as usize * mw + (x - x0) as usize];
            if m <= 0.0 {
                continue;
            }
            let a = m * strength * region.coverage(x, y);
            if b.erase {
                s.erase(x, y, a);
            } else {
                s.over(x, y, b.rgb, a);
            }
        }
    }
    Some((x0, y0, x1, y1))
}

/// A stroke that grows while the pointer moves: only the new dabs are stamped into the coverage mask, and only the
/// tiles they touch are laid on the surface again. This draws the live preview; the stroke that is committed is
/// [`stroke`], which gives the same picture.
pub struct LiveStroke {
    b: Brush,
    region: Region,
    base: Surface,
    cur: Surface,
    mask: Vec<Option<Vec<f32>>>,
    last: Option<Dab>,
    dirty: Vec<usize>,
    /// How many of the stroke's points have been added.
    pub n: usize,
}

impl LiveStroke {
    pub fn new(base: Surface, b: Brush, region: Region) -> Self {
        let cur = base.clone();
        let count = (base.tiles_x() * base.height().div_ceil(crate::surface::TILE)) as usize;
        LiveStroke { b, region, base, cur, mask: vec![None; count], last: None, dirty: Vec::new(), n: 0 }
    }

    fn stamp(&mut self, cx: f32, cy: f32, pressure: f32) {
        let (w, h) = (self.base.width(), self.base.height());
        let (rx0, ry0, rx1, ry1) = self.region.bounds(w, h);
        let r = (self.b.size * pressure.clamp(0.05, 1.0)).max(1.0) / 2.0;
        let sx0 = ((cx - r - 1.0).floor().max(rx0 as f32)) as u32;
        let sx1 = ((cx + r + 1.0).ceil().min(rx1 as f32).max(0.0)) as u32;
        let sy0 = ((cy - r - 1.0).floor().max(ry0 as f32)) as u32;
        let sy1 = ((cy + r + 1.0).ceil().min(ry1 as f32).max(0.0)) as u32;
        let t = crate::surface::TILE;
        let tx = self.base.tiles_x();
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let a = falloff((dx * dx + dy * dy).sqrt(), r, self.b.hardness);
                if a <= 0.0 {
                    continue;
                }
                let idx = ((y / t) * tx + x / t) as usize;
                let tile = self.mask[idx].get_or_insert_with(|| vec![0.0; (t * t) as usize]);
                let m = &mut tile[((y % t) * t + x % t) as usize];
                if a > *m {
                    *m = a;
                }
                if !self.dirty.contains(&idx) {
                    self.dirty.push(idx);
                }
            }
        }
    }

    /// Adds dabs after the ones already added.
    pub fn add(&mut self, dabs: &[Dab]) {
        let spacing = (self.b.size * 0.12).max(0.75);
        for d in dabs {
            let Some(mut last) = self.last else {
                self.stamp(d.x, d.y, d.pressure);
                self.last = Some(*d);
                continue;
            };
            let (dx, dy) = (d.x - last.x, d.y - last.y);
            let len = (dx * dx + dy * dy).sqrt();
            let n = (len / spacing).floor() as u32;
            for i in 1..=n {
                let t = (i as f32 * spacing) / len;
                self.stamp(last.x + dx * t, last.y + dy * t, last.pressure + (d.pressure - last.pressure) * t);
            }
            if n > 0 {
                let t = (n as f32 * spacing) / len;
                last = Dab { x: last.x + dx * t, y: last.y + dy * t, pressure: last.pressure + (d.pressure - last.pressure) * t };
            }
            if len < spacing && n == 0 {
                last = *d;
                self.stamp(d.x, d.y, d.pressure);
            }
            self.last = Some(last);
        }
    }

    /// The surface with the stroke so far: lays the touched tiles on the base again.
    pub fn surface(&mut self) -> &Surface {
        let t = crate::surface::TILE;
        let tx = self.base.tiles_x();
        let strength = self.b.opacity.clamp(0.0, 1.0);
        for idx in std::mem::take(&mut self.dirty) {
            self.cur.reset_tile(&self.base, idx);
            let Some(mask) = &self.mask[idx] else { continue };
            let (x0, y0) = ((idx as u32 % tx) * t, (idx as u32 / tx) * t);
            for y in y0..(y0 + t).min(self.base.height()) {
                for x in x0..(x0 + t).min(self.base.width()) {
                    let m = mask[((y - y0) * t + (x - x0)) as usize];
                    if m <= 0.0 {
                        continue;
                    }
                    let a = m * strength * self.region.coverage(x, y);
                    if self.b.erase {
                        self.cur.erase(x, y, a);
                    } else {
                        self.cur.over(x, y, self.b.rgb, a);
                    }
                }
            }
        }
        &self.cur
    }
}
