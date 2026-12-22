//! Poses a document at a time: each animated object takes the offset its effects give it at `t`.

use std::f64::consts::TAU;

use std::sync::Arc;

use brum_doc::appearance::Dash;
use brum_doc::motion::{Anim, Dir, Effect, Phase, Use};
use brum_doc::objects_on_path::{Measured, path_length};
use brum_doc::appearance::FillLayer;
use brum_doc::motion::DrawMode;
use brum_doc::{Appearance, AppearanceItem, Document, Node, NodeId, NodeKind};
use craft_geom::{Affine, PathData, Point, SubPath};
use craft_time::Tick;

/// What the effects on one object add up to at one moment.
struct Offset {
    dx: f64,
    dy: f64,
    scale: f64,
    turn: f64,
    opacity: f64,
    hidden: bool,
    /// Typewriter: the share of the text's characters shown.
    reveal: Option<f64>,
    /// Draw: how far the lines are drawn (0 to 1), while they are not drawn whole.
    draw: Option<f64>,
    /// Draw in Pen mode: a dot rides the line's head.
    pen: bool,
    /// Wipe: how much of the object shows (0 to 1) and the side it opens from.
    wipe: Option<(f64, Dir)>,
}

impl Offset {
    fn rest() -> Offset {
        Offset { dx: 0.0, dy: 0.0, scale: 1.0, turn: 0.0, opacity: 1.0, hidden: false, reveal: None, draw: None, pen: false, wipe: None }
    }
    fn is_rest(&self) -> bool {
        !self.hidden && self.dx == 0.0 && self.dy == 0.0 && self.scale == 1.0 && self.turn == 0.0 && self.opacity == 1.0 && self.reveal.is_none() && self.draw.is_none() && self.wipe.is_none()
    }
}

/// Why an effect is not applied by [`pose`], or `None` when it is. Every effect is applied now.
pub fn unsupported(_effect: Effect) -> Option<&'static str> {
    None
}

fn add(o: &mut Offset, u: &Use, t: f64, page: (f64, f64)) {
    let start = u.start.seconds();
    let dur = u.duration.seconds().max(1e-6);
    // `h` is how far the object is from resting: 1 hidden away, 0 at rest.
    let h = match u.phase {
        Phase::In => {
            if t < start {
                o.hidden = true;
                1.0
            } else {
                1.0 - u.ease.apply((t - start) / dur)
            }
        }
        Phase::Out => {
            if t < start {
                0.0
            } else if t >= start + dur {
                o.hidden = true;
                1.0
            } else {
                u.ease.apply((t - start) / dur)
            }
        }
        Phase::Loop => {
            if t < start {
                0.0
            } else {
                let q = ((t - start) / dur).fract();
                0.5 - 0.5 * (TAU * q).cos()
            }
        }
    };
    let looped = u.phase == Phase::Loop;
    match u.effect {
        Effect::Fade => o.opacity *= if looped { 1.0 - 0.6 * h } else { (1.0 - h).clamp(0.0, 1.0) },
        Effect::Slide => {
            let (vx, vy) = u.dir.from_vector();
            let reach = if matches!(u.dir, Dir::Left | Dir::Right) { page.0 } else { page.1 } * 0.4;
            let k = if looped { 0.15 } else { 1.0 };
            o.dx += vx * h * reach * k;
            o.dy += vy * h * reach * k;
        }
        Effect::Pop => {
            if looped {
                o.scale *= 1.0 + 0.12 * h;
            } else {
                o.scale *= 0.5 + 0.5 * (1.0 - h);
                o.opacity *= (1.0 - h).clamp(0.0, 1.0);
            }
        }
        Effect::Rise => {
            o.dy += h * page.1 * if looped { -0.03 } else { 0.1 };
            if !looped {
                o.opacity *= (1.0 - h).clamp(0.0, 1.0);
            }
        }
        Effect::Scale => o.scale *= if looped { 1.0 - 0.25 * h } else { (1.0 - h).max(0.001) },
        Effect::Spin => {
            if looped {
                o.turn += TAU * ((t - start).max(0.0) / dur).fract();
            } else {
                o.turn -= h * TAU * 0.5;
                o.scale *= 1.0 - 0.4 * h;
                o.opacity *= (1.0 - h).clamp(0.0, 1.0);
            }
        }
        Effect::Move => {
            let to = u.to.unwrap_or([0.0, 0.0]);
            let p = if t < start { 0.0 } else { u.ease.apply((t - start) / dur) };
            o.dx += to[0] * p;
            o.dy += to[1] * p;
        }
        Effect::Typewriter => {
            let p = ((t - start) / dur).clamp(0.0, 1.0);
            o.reveal = Some(match u.phase {
                Phase::Out => 1.0 - p,
                _ => p,
            });
            if u.phase == Phase::Out && t < start {
                o.reveal = None;
            }
        }
        Effect::Draw => {
            let p = ((t - start) / dur).clamp(0.0, 1.0);
            let shown = match u.phase {
                Phase::Out => 1.0 - p,
                _ => p,
            };
            if shown < 1.0 {
                o.draw = Some(shown);
                o.pen = u.mode == DrawMode::Pen;
            }
        }
        Effect::Wipe => {
            let p = u.ease.apply(((t - start) / dur).clamp(0.0, 1.0));
            let shown = if u.phase == Phase::Out { 1.0 - p } else { p };
            if shown < 1.0 {
                o.wipe = Some((shown, u.dir));
            }
        }
    }
}

fn offset(anim: &Anim, t: f64, page: (f64, f64)) -> Offset {
    let mut o = Offset::rest();
    for u in &anim.uses {
        add(&mut o, u, t, page);
    }
    o
}

/// `doc` as it stands `local` into the page `artboard`: every object animated on that page, moved
/// from its drawn pose by what its effects give at that moment. A document without motion, or a
/// moment with every object at rest, comes back as it is.
pub fn pose(doc: &Document, artboard: u32, local: Tick) -> Document {
    let mut out = doc.clone();
    let Some(board) = doc.artboards.iter().find(|a| a.id == artboard) else { return out };
    let page = (board.rect.width(), board.rect.height());
    let t = local.seconds();
    for (id, anim) in doc.motion.anims.iter().filter(|(_, a)| a.scene == artboard) {
        let o = offset(anim, t, page);
        if o.is_rest() {
            continue;
        }
        let Some(node) = out.node_mut(*id) else { continue };
        if o.hidden {
            node.opacity = 0.0;
            continue;
        }
        if let Some(r) = o.reveal {
            type_on(node, r);
        }
        if let Some(p) = o.draw {
            let mut tip = None;
            draw_tree(node, p, &mut tip);
            if o.pen
                && let Some((at, paint, width)) = tip
            {
                pen_tip(node, at, paint, width);
            }
        }
        let centre = node.visual_bounds().map(|b| b.center());
        if let Some(c) = centre {
            let m = Affine::translate((c.x + o.dx, c.y + o.dy)) * Affine::rotate(o.turn) * Affine::scale(o.scale) * Affine::translate((-c.x, -c.y));
            node.transform(m, true);
        }
        node.opacity = (f64::from(node.opacity) * o.opacity).clamp(0.0, 1.0) as f32;
        if let Some((share, side)) = o.wipe {
            wipe(node, share, side);
        }
    }
    out
}

/// Typewriter: keeps the first `share` of the text's characters (in every run, in order).
fn type_on(node: &mut Node, share: f64) {
    let NodeKind::Text(t) = &mut node.kind else { return };
    let total: usize = t.runs.iter().map(|r| r.text.chars().count()).sum();
    let mut left = (share.clamp(0.0, 1.0) * total as f64).floor() as usize;
    for run in &mut t.runs {
        let n = run.text.chars().count();
        if left >= n {
            left -= n;
        } else {
            run.text = run.text.chars().take(left).collect();
            left = 0;
        }
    }
    // Keep one empty run so the text object stays valid with nothing typed yet.
    let first = t.runs.first().cloned();
    t.runs.retain(|r| !r.text.is_empty());
    if t.runs.is_empty()
        && let Some(mut f) = first
    {
        f.text.clear();
        f.inline = None;
        t.runs.push(f);
    }
}

/// Draw: the lines of `node` are drawn up to `p` of the way, one path after another, and the fills
/// wait until they are all drawn. A path without a stroke has nothing to draw: it shows only at
/// the end.
fn draw_tree(node: &mut Node, p: f64, tip: &mut Option<(Point, brum_color::Paint, f64)>) {
    if let NodeKind::Compound { children, .. } = &node.kind {
        let first = children.first().and_then(|c| c.path_data());
        let len = first.and_then(path_length).map(|(l, _)| l);
        note_tip(node, first, p, tip);
        draw_leaf(node, len, p);
        return;
    }
    if let Some(kids) = node.children_mut() {
        let k = kids.len().max(1) as f64;
        for (i, c) in kids.iter_mut().enumerate() {
            draw_tree(Arc::make_mut(c), (p * k - i as f64).clamp(0.0, 1.0), tip);
        }
        node.appearance.items.retain(|i| !i.is_fill());
        return;
    }
    let len = node.path_data().and_then(path_length).map(|(l, _)| l);
    note_tip(node, node.path_data(), p, tip);
    draw_leaf(node, len, p);
}

/// Remembers where the line head is, for the pen tip, while this path is being drawn.
fn note_tip(node: &Node, path: Option<&PathData>, p: f64, tip: &mut Option<(Point, brum_color::Paint, f64)>) {
    if !(p > 0.0 && p < 1.0) {
        return;
    }
    let (Some(path), Some(m)) = (path, path.and_then(Measured::new)) else { return };
    let _ = path;
    let Some(st) = node.appearance.stroke() else { return };
    let at = m.spine().at_length(m.length() * p).0;
    *tip = Some((at, st.paint.clone(), st.width));
}

/// Draw, Pen mode: a dot in the line's colour sits on the head of the line as it is drawn.
fn pen_tip(node: &mut Node, at: Point, paint: brum_color::Paint, width: f64) {
    let r = (width * 2.5).max(5.0);
    let ring: Vec<Point> = (0..16).map(|i| Point::new(at.x + r * (TAU * f64::from(i) / 16.0).cos(), at.y + r * (TAU * f64::from(i) / 16.0).sin())).collect();
    let dot = Node::path(
        NodeId(u64::MAX - 3),
        PathData::new(vec![SubPath::polyline(&ring, true)]),
        Appearance { items: vec![AppearanceItem::Fill(FillLayer::new(paint))], ..Appearance::default() },
    );
    let inner = std::mem::replace(node, Node::new(NodeId(u64::MAX - 4), NodeKind::Group { children: Vec::new(), clip: false }));
    if let NodeKind::Group { children, .. } = &mut node.kind {
        children.push(Arc::new(inner));
        children.push(Arc::new(dot));
    }
}

fn draw_leaf(node: &mut Node, len: Option<f64>, p: f64) {
    node.appearance.items.retain(|i| !i.is_fill());
    let Some(len) = len.filter(|l| *l > 0.0) else { return };
    for item in &mut node.appearance.items {
        if let AppearanceItem::Stroke(st) = item {
            st.dash = Some(Dash { pattern: vec![len, len], offset: len * (1.0 - p), align_corners: false });
        }
    }
}

/// Wipe: the object sits in a clipping group whose rectangle covers `share` of its bounds, opening
/// from `side`.
fn wipe(node: &mut Node, share: f64, side: Dir) {
    let Some(b) = node.visual_bounds() else { return };
    let share = share.clamp(0.0, 1.0);
    let (x0, y0, x1, y1) = match side {
        Dir::Left => (b.x0, b.y0, b.x0 + b.width() * share, b.y1),
        Dir::Right => (b.x1 - b.width() * share, b.y0, b.x1, b.y1),
        Dir::Up => (b.x0, b.y0, b.x1, b.y0 + b.height() * share),
        Dir::Down => (b.x0, b.y1 - b.height() * share, b.x1, b.y1),
    };
    let corners = [Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1), Point::new(x0, y1)];
    let mask = Node::path(NodeId(u64::MAX - 1), PathData::new(vec![SubPath::polyline(&corners, true)]), Appearance::default());
    let inner = std::mem::replace(node, Node::new(NodeId(u64::MAX - 2), NodeKind::Group { children: Vec::new(), clip: true }));
    if let NodeKind::Group { children, .. } = &mut node.kind {
        children.push(Arc::new(mask));
        children.push(Arc::new(inner));
    }
}
