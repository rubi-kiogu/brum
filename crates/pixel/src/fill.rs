//! The bucket: a contiguous fill of the pixels near the clicked pixel's colour.

use crate::{Region, Surface};

fn near(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    // A fully transparent pixel is the same as any other transparent one, whatever its hidden colour.
    if a[3] == 0 && b[3] == 0 {
        return true;
    }
    a.iter().zip(&b).all(|(p, q)| p.abs_diff(*q) <= tol)
}

/// Fills the area around (x, y) whose pixels differ from the clicked one by at most `tolerance` (0..255 in
/// each channel), inside `region`, with `rgb` at `opacity`. Edges are not smoothed. Returns the number of
/// pixels filled (0 when the click is outside the surface or the region).
pub fn flood(s: &mut Surface, x: u32, y: u32, tolerance: u8, rgb: [u8; 3], opacity: f32, region: &Region) -> usize {
    let (w, h) = (s.width(), s.height());
    if x >= w || y >= h || region.coverage(x, y) <= 0.0 {
        return 0;
    }
    let seed = s.get(x, y);
    let mut seen = vec![false; w as usize * h as usize];
    let mut todo = vec![(x, y)];
    let mut found: Vec<(u32, u32)> = Vec::new();
    while let Some((px, py)) = todo.pop() {
        let at = |x: u32, y: u32| y as usize * w as usize + x as usize;
        if seen[at(px, py)] {
            continue;
        }
        let (mut l, mut r) = (px, px);
        let ok = |x: u32, s: &Surface, seen: &[bool]| !seen[at(x, py)] && near(s.get(x, py), seed, tolerance) && region.coverage(x, py) > 0.0;
        if !ok(px, s, &seen) {
            continue;
        }
        while l > 0 && ok(l - 1, s, &seen) {
            l -= 1;
        }
        while r + 1 < w && ok(r + 1, s, &seen) {
            r += 1;
        }
        for i in l..=r {
            seen[at(i, py)] = true;
            found.push((i, py));
            if py > 0 && !seen[at(i, py - 1)] {
                todo.push((i, py - 1));
            }
            if py + 1 < h && !seen[at(i, py + 1)] {
                todo.push((i, py + 1));
            }
        }
    }
    for &(fx, fy) in &found {
        s.over(fx, fy, rgb, opacity.clamp(0.0, 1.0) * region.coverage(fx, fy));
    }
    found.len()
}
