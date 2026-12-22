//! A page's live area: the rectangle inside the margins and its columns.

use brum_doc::layout::PageSetup;
use craft_geom::Rect;

/// The area inside the margins of `page` (a page rectangle in document points).
pub fn live_area(page: Rect, s: &PageSetup) -> Rect {
    let m = s.margins;
    let r = Rect::new(page.x0 + m.left, page.y0 + m.top, page.x1 - m.right, page.y1 - m.bottom);
    if r.width() > 0.0 && r.height() > 0.0 { r } else { page }
}

/// The column rectangles of `page`, left to right, inside the margins.
pub fn columns(page: Rect, s: &PageSetup) -> Vec<Rect> {
    let live = live_area(page, s);
    let n = s.columns.clamp(1, 24);
    let gutter = s.gutter.max(0.0).min(live.width() / f64::from(n) / 2.0);
    let w = (live.width() - gutter * f64::from(n - 1)) / f64::from(n);
    (0..n).map(|i| {
        let x = live.x0 + f64::from(i) * (w + gutter);
        Rect::new(x, live.y0, x + w, live.y1)
    }).collect()
}

/// `s` as the page on the given side of a spread sees it: a left-hand page's left and right margins are swapped
/// (the left one is the inside margin, next to the binding).
pub fn for_side(s: &PageSetup, left_hand: bool) -> PageSetup {
    let mut o = s.clone();
    if left_hand {
        std::mem::swap(&mut o.margins.left, &mut o.margins.right);
    }
    o
}
