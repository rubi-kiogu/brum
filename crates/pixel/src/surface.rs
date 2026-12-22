//! The tiled surface: straight (not premultiplied) RGBA8, in tiles of [`TILE`] pixels. A tile that was
//! never painted is `None` and costs nothing.

use std::sync::Arc;

pub const TILE: u32 = 128;

/// Largest side of a surface. On the web build the whole surface must also fit [`MAX_PIXELS`].
pub const MAX_SIDE: u32 = 4096;

/// Most pixels a surface holds: 4 megapixels on the web build (16 MB), 12 on desktop (48 MB).
#[cfg(target_arch = "wasm32")]
pub const MAX_PIXELS: u64 = 4_000_000;
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_PIXELS: u64 = 12_000_000;

#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceError {
    Empty,
    TooLarge { w: u32, h: u32 },
    Bytes,
    Decode(String),
}

impl std::fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SurfaceError::Empty => write!(f, "a surface needs at least 1 × 1 pixel"),
            SurfaceError::TooLarge { w, h } => write!(
                f,
                "{w} × {h} pixels is too large: Brum keeps a pixel layer to {MAX_SIDE} pixels a side and {} megapixels",
                MAX_PIXELS / 1_000_000
            ),
            SurfaceError::Bytes => write!(f, "the pixel data does not match the size"),
            SurfaceError::Decode(e) => write!(f, "the image can't be read: {e}"),
        }
    }
}

impl std::error::Error for SurfaceError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub px: Vec<u8>,
}

impl Tile {
    fn blank() -> Self {
        Tile { px: vec![0; (TILE * TILE * 4) as usize] }
    }
}

#[derive(Clone, Debug)]
pub struct Surface {
    w: u32,
    h: u32,
    tx: u32,
    tiles: Vec<Option<Arc<Tile>>>,
}

impl Surface {
    pub fn check_size(w: u32, h: u32) -> Result<(), SurfaceError> {
        if w == 0 || h == 0 {
            return Err(SurfaceError::Empty);
        }
        if w > MAX_SIDE || h > MAX_SIDE || u64::from(w) * u64::from(h) > MAX_PIXELS {
            return Err(SurfaceError::TooLarge { w, h });
        }
        Ok(())
    }

    /// A transparent surface.
    pub fn new(w: u32, h: u32) -> Result<Self, SurfaceError> {
        Self::check_size(w, h)?;
        let (tx, ty) = (w.div_ceil(TILE), h.div_ceil(TILE));
        Ok(Surface { w, h, tx, tiles: vec![None; (tx * ty) as usize] })
    }

    pub fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Result<Self, SurfaceError> {
        Self::check_size(w, h)?;
        if rgba.len() as u64 != u64::from(w) * u64::from(h) * 4 {
            return Err(SurfaceError::Bytes);
        }
        let mut s = Surface::new(w, h)?;
        for y in 0..h {
            let row = &rgba[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
            if row.chunks_exact(4).all(|p| p[3] == 0) {
                continue;
            }
            for x in 0..w {
                let p = &row[(x * 4) as usize..(x * 4 + 4) as usize];
                if p[3] != 0 {
                    s.put(x, y, [p[0], p[1], p[2], p[3]]);
                }
            }
        }
        Ok(s)
    }

    pub fn width(&self) -> u32 {
        self.w
    }
    pub fn height(&self) -> u32 {
        self.h
    }

    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.w as usize * self.h as usize * 4];
        for (i, t) in self.tiles.iter().enumerate() {
            let Some(t) = t else { continue };
            let (tx, ty) = (i as u32 % self.tx, i as u32 / self.tx);
            let (x0, y0) = (tx * TILE, ty * TILE);
            let (cw, ch) = (TILE.min(self.w - x0), TILE.min(self.h - y0));
            for y in 0..ch {
                let src = &t.px[(y * TILE * 4) as usize..(y * TILE * 4 + cw * 4) as usize];
                let at = (((y0 + y) * self.w + x0) * 4) as usize;
                out[at..at + (cw * 4) as usize].copy_from_slice(src);
            }
        }
        out
    }

    pub fn get(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.w || y >= self.h {
            return [0; 4];
        }
        match &self.tiles[((y / TILE) * self.tx + x / TILE) as usize] {
            None => [0; 4],
            Some(t) => {
                let i = (((y % TILE) * TILE + x % TILE) * 4) as usize;
                [t.px[i], t.px[i + 1], t.px[i + 2], t.px[i + 3]]
            }
        }
    }

    /// The tile that holds pixel (x, y), copied first when another surface shares it.
    fn tile_mut(&mut self, x: u32, y: u32) -> &mut Tile {
        let i = ((y / TILE) * self.tx + x / TILE) as usize;
        Arc::make_mut(self.tiles[i].get_or_insert_with(|| Arc::new(Tile::blank())))
    }

    pub fn put(&mut self, x: u32, y: u32, c: [u8; 4]) {
        if x >= self.w || y >= self.h {
            return;
        }
        let i = (((y % TILE) * TILE + x % TILE) * 4) as usize;
        self.tile_mut(x, y).px[i..i + 4].copy_from_slice(&c);
    }

    /// Paints `rgb` over (x, y) with `a` (0..1): normal blending of straight alpha.
    pub fn over(&mut self, x: u32, y: u32, rgb: [u8; 3], a: f32) {
        if a <= 0.0 || x >= self.w || y >= self.h {
            return;
        }
        let d = self.get(x, y);
        let (da, a) = (f32::from(d[3]) / 255.0, a.min(1.0));
        let oa = a + da * (1.0 - a);
        if oa <= 0.0 {
            return;
        }
        let mix = |s: u8, d: u8| ((f32::from(s) * a + f32::from(d) * da * (1.0 - a)) / oa).round().clamp(0.0, 255.0) as u8;
        self.put(x, y, [mix(rgb[0], d[0]), mix(rgb[1], d[1]), mix(rgb[2], d[2]), (oa * 255.0).round() as u8]);
    }

    /// Removes `a` (0..1) of the pixel's coverage.
    pub fn erase(&mut self, x: u32, y: u32, a: f32) {
        if a <= 0.0 || x >= self.w || y >= self.h {
            return;
        }
        let d = self.get(x, y);
        if d[3] == 0 {
            return;
        }
        let na = (f32::from(d[3]) * (1.0 - a.min(1.0))).round() as u8;
        self.put(x, y, [d[0], d[1], d[2], na]);
    }

    /// How many tiles hold pixels, and how many of them `other` shares by pointer (what an undo step
    /// keeps without copying).
    pub fn tiles_used(&self) -> usize {
        self.tiles.iter().flatten().count()
    }
    pub fn tiles_shared_with(&self, other: &Surface) -> usize {
        self.tiles.iter().zip(&other.tiles).filter(|(a, b)| matches!((a, b), (Some(a), Some(b)) if Arc::ptr_eq(a, b))).count()
    }

    pub fn tiles_in(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> impl Iterator<Item = (u32, u32)> + '_ {
        let (a, b) = (x0 / TILE, y0 / TILE);
        let (c, d) = (x1.min(self.w).saturating_sub(1) / TILE, y1.min(self.h).saturating_sub(1) / TILE);
        (b..=d).flat_map(move |ty| (a..=c).map(move |tx| (tx, ty)))
    }

    /// Is the tile at tile coordinates (tx, ty) never painted?
    pub fn tile_blank(&self, tx: u32, ty: u32) -> bool {
        self.tiles.get((ty * self.tx + tx) as usize).is_none_or(Option::is_none)
    }

    /// Tiles across.
    pub fn tiles_x(&self) -> u32 {
        self.tx
    }

    /// Makes tile number `idx` the same as in `from` (a surface of the same size): a pointer copy.
    pub fn reset_tile(&mut self, from: &Surface, idx: usize) {
        if let (Some(t), Some(f)) = (self.tiles.get_mut(idx), from.tiles.get(idx)) {
            *t = f.clone();
        }
    }
}
