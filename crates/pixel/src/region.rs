//! Where an edit may change pixels: the whole layer, or a rectangle or ellipse (pixel space).

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Region {
    #[default]
    All,
    Rect { x0: f32, y0: f32, x1: f32, y1: f32 },
    Ellipse { x0: f32, y0: f32, x1: f32, y1: f32 },
}

impl Region {
    /// How much of the pixel (x, y) the region covers: 0 outside, 1 inside, partial on an ellipse's edge.
    pub fn coverage(&self, x: u32, y: u32) -> f32 {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        match *self {
            Region::All => 1.0,
            Region::Rect { x0, y0, x1, y1 } => f32::from(cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1),
            Region::Ellipse { x0, y0, x1, y1 } => {
                let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
                if rx <= 0.0 || ry <= 0.0 {
                    return 0.0;
                }
                let (dx, dy) = ((cx - (x0 + rx)) / rx, (cy - (y0 + ry)) / ry);
                let d = (dx * dx + dy * dy).sqrt();
                // About one pixel of soft edge.
                let edge = 1.0 / rx.min(ry).max(1.0);
                ((1.0 - d) / edge + 0.5).clamp(0.0, 1.0)
            }
        }
    }

    pub fn is_all(&self) -> bool {
        matches!(self, Region::All)
    }

    /// The pixel box the region can touch, clipped to a w × h surface: (x0, y0, x1, y1), end exclusive.
    pub fn bounds(&self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        match *self {
            Region::All => (0, 0, w, h),
            Region::Rect { x0, y0, x1, y1 } | Region::Ellipse { x0, y0, x1, y1 } => {
                let c = |v: f32, hi: u32| v.max(0.0).min(hi as f32);
                (c(x0.floor(), w) as u32, c(y0.floor(), h) as u32, c(x1.ceil(), w) as u32, c(y1.ceil(), h) as u32)
            }
        }
    }
}
