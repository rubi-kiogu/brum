//! Rendering frames: one page at a moment, and the blend of two pages in a transition.

use brum_doc::Document;
use brum_doc::motion::{Dir, Transition, TransitionKind};
use brum_render::Renderer;
use craft_time::Tick;

use crate::{Layout, pose};

/// A rendered frame: opaque RGBA8, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

const PAPER: [u8; 4] = [255, 255, 255, 255];

/// Page `artboard` of `doc`, `local` into it, drawn to fit a `width` x `height` frame (centred, the
/// rest left as paper when the page has another shape).
pub fn page_frame(r: &mut Renderer, doc: &Document, artboard: u32, local: Tick, width: u32, height: u32) -> Frame {
    let width = width.max(1);
    let height = height.max(1);
    let mut canvas = Frame { width, height, rgba: PAPER.repeat((width * height) as usize) };
    let Some(board) = doc.artboards.iter().find(|a| a.id == artboard) else { return canvas };
    let (rw, rh) = (board.rect.width().max(1e-6), board.rect.height().max(1e-6));
    let scale = (f64::from(width) / rw).min(f64::from(height) / rh);
    let posed = pose(doc, artboard, local);
    let img = r.render_region(&posed, board.rect, scale, true);
    let ox = (width.saturating_sub(img.width)) / 2;
    let oy = (height.saturating_sub(img.height)) / 2;
    let copy_w = img.width.min(width) as usize;
    for row in 0..img.height.min(height) {
        let src = (row * img.width) as usize * 4;
        let dst = ((row + oy) * width + ox) as usize * 4;
        canvas.rgba[dst..dst + copy_w * 4].copy_from_slice(&img.pixels[src..src + copy_w * 4]);
    }
    canvas
}

/// The frame at global time `t`: the page playing then, blended with the one before it while a
/// transition plays.
pub fn frame_at(r: &mut Renderer, doc: &Document, layout: &Layout, t: Tick, width: u32, height: u32) -> Frame {
    let Some((i, local)) = layout.locate(t) else {
        return Frame { width: width.max(1), height: height.max(1), rgba: PAPER.repeat((width.max(1) * height.max(1)) as usize) };
    };
    let e = layout.entries[i];
    let now = page_frame(r, doc, e.artboard, local, width, height);
    let Some(tr) = e.transition.filter(|_| i > 0) else { return now };
    let span = tr.duration.min(e.duration);
    if span <= Tick::ZERO || local >= span {
        return now;
    }
    let before = layout.entries[i - 1];
    let was = page_frame(r, doc, before.artboard, before.duration, width, height);
    let p = tr.ease.apply(local.seconds() / span.seconds().max(1e-9)).clamp(0.0, 1.0);
    blend(&was, &now, tr, p)
}

fn lerp(a: u8, b: u8, p: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * p).round().clamp(0.0, 255.0) as u8
}

/// `over` shown over `base` shifted by (`ox`, `oy`) pixels; what the shift uncovers shows `base`.
fn shifted(base: &Frame, over: &Frame, ox: i64, oy: i64) -> Frame {
    let (w, h) = (i64::from(base.width), i64::from(base.height));
    let mut out = base.clone();
    for y in 0..h {
        let sy = y - oy;
        if !(0..h).contains(&sy) {
            continue;
        }
        for x in 0..w {
            let sx = x - ox;
            if (0..w).contains(&sx) {
                let d = ((y * w + x) * 4) as usize;
                let s = ((sy * w + sx) * 4) as usize;
                out.rgba[d..d + 4].copy_from_slice(&over.rgba[s..s + 4]);
            }
        }
    }
    out
}

fn blend(was: &Frame, now: &Frame, tr: Transition, p: f64) -> Frame {
    let (w, h) = (f64::from(now.width), f64::from(now.height));
    let (vx, vy) = tr.dir.from_vector();
    match tr.kind {
        TransitionKind::Fade => {
            let rgba = was.rgba.iter().zip(&now.rgba).map(|(a, b)| lerp(*a, *b, p)).collect();
            Frame { width: now.width, height: now.height, rgba }
        }
        // The new page slides in over the old one, which stays.
        TransitionKind::Slide => shifted(was, now, (vx * (1.0 - p) * w).round() as i64, (vy * (1.0 - p) * h).round() as i64),
        // Both pages move: the old one pushed out by the new one.
        TransitionKind::Push => {
            let ahead = shifted(&blank(now), now, (vx * (1.0 - p) * w).round() as i64, (vy * (1.0 - p) * h).round() as i64);
            let (nx, ny) = (-vx * p * w, -vy * p * h);
            let behind = shifted(&blank(now), was, nx.round() as i64, ny.round() as i64);
            let (cx, cy) = (vx * (1.0 - p) * w, vy * (1.0 - p) * h);
            // Where the new page covers a pixel it wins, else the old page shows.
            let mut out = behind;
            let (iw, ih) = (i64::from(now.width), i64::from(now.height));
            for y in 0..ih {
                for x in 0..iw {
                    let (sx, sy) = (x - cx.round() as i64, y - cy.round() as i64);
                    if (0..iw).contains(&sx) && (0..ih).contains(&sy) {
                        let d = ((y * iw + x) * 4) as usize;
                        out.rgba[d..d + 4].copy_from_slice(&ahead.rgba[d..d + 4]);
                    }
                }
            }
            out
        }
        // The new page is uncovered from the side it comes from.
        TransitionKind::Wipe => {
            let mut out = was.clone();
            let (iw, ih) = (now.width as usize, now.height as usize);
            for y in 0..ih {
                for x in 0..iw {
                    let (fx, fy) = ((x as f64 + 0.5) / w, (y as f64 + 0.5) / h);
                    let reveal = match tr.dir {
                        Dir::Left => fx <= p,
                        Dir::Right => 1.0 - fx <= p,
                        Dir::Up => fy <= p,
                        Dir::Down => 1.0 - fy <= p,
                    };
                    if reveal {
                        let d = (y * iw + x) * 4;
                        out.rgba[d..d + 4].copy_from_slice(&now.rgba[d..d + 4]);
                    }
                }
            }
            out
        }
    }
}

fn blank(like: &Frame) -> Frame {
    Frame { width: like.width, height: like.height, rgba: PAPER.repeat((like.width * like.height) as usize) }
}
