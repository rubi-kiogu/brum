//! The Pixel studio's tools: Brush, Eraser, Fill, and the rectangular and elliptical selections. Each only
//! sends `pixel.*` commands (a stroke is one Begin, the previews, one Commit: one undo step). Size, hardness,
//! opacity and fill tolerance are shared by the tools and kept while another tool is chosen.

use std::sync::Mutex;

use craft_geom::{BezPath, Point, Rect};
use serde_json::{Value, json};

use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey, option_check};

pub const BRUSH: &str = "pixelBrush";
pub const ERASER: &str = "pixelEraser";
pub const FILL: &str = "pixelFill";
pub const RECT: &str = "pixelRect";
pub const ELLIPSE: &str = "pixelEllipse";
pub const IDS: [&str; 5] = [BRUSH, ERASER, FILL, RECT, ELLIPSE];

const INK: [u8; 3] = [0x2d, 0x28, 0x25];

#[derive(Clone, Copy)]
struct Opts {
    /// Document points across.
    size: f64,
    hardness: f64,
    opacity: f64,
    tolerance: f64,
}

static OPTS: Mutex<Opts> = Mutex::new(Opts { size: 24.0, hardness: 0.8, opacity: 1.0, tolerance: 32.0 });

fn opts() -> Opts {
    *OPTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct PixelTool {
    id: &'static str,
    points: Vec<[f64; 3]>,
    down: bool,
    start: Option<Point>,
    now: Point,
    hover: Option<Point>,
}

impl PixelTool {
    pub fn new(id: &'static str) -> Self {
        PixelTool { id, points: Vec::new(), down: false, start: None, now: Point::ZERO, hover: None }
    }

    fn paints(&self) -> bool {
        self.id == BRUSH || self.id == ERASER
    }

    fn stroke(&self, live: bool) -> Action {
        let o = opts();
        let mut p = json!({ "points": self.points, "size": o.size, "hardness": o.hardness, "opacity": o.opacity });
        if self.id == ERASER {
            p["erase"] = json!(true);
        }
        if live {
            p["preview"] = json!(true);
        }
        Action::Preview("pixel.stroke".into(), p)
    }

    fn select_params(&self, a: Point, b: Point) -> Value {
        json!({ "shape": if self.id == ELLIPSE { "ellipse" } else { "rect" }, "x": a.x.min(b.x), "y": a.y.min(b.y), "width": (b.x - a.x).abs(), "height": (b.y - a.y).abs() })
    }
}

fn circle(c: Point, r: f64) -> BezPath {
    let k = 0.552_284_749_8 * r;
    let mut p = BezPath::new();
    p.move_to((c.x + r, c.y));
    p.curve_to((c.x + r, c.y + k), (c.x + k, c.y + r), (c.x, c.y + r));
    p.curve_to((c.x - k, c.y + r), (c.x - r, c.y + k), (c.x - r, c.y));
    p.curve_to((c.x - r, c.y - k), (c.x - k, c.y - r), (c.x, c.y - r));
    p.curve_to((c.x + k, c.y - r), (c.x + r, c.y - k), (c.x + r, c.y));
    p.close_path();
    p
}

fn ellipse_in(r: Rect) -> BezPath {
    let (c, rx, ry) = (Point::new((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0), r.width() / 2.0, r.height() / 2.0);
    let (kx, ky) = (0.552_284_749_8 * rx, 0.552_284_749_8 * ry);
    let mut p = BezPath::new();
    p.move_to((c.x + rx, c.y));
    p.curve_to((c.x + rx, c.y + ky), (c.x + kx, c.y + ry), (c.x, c.y + ry));
    p.curve_to((c.x - kx, c.y + ry), (c.x - rx, c.y + ky), (c.x - rx, c.y));
    p.curve_to((c.x - rx, c.y - ky), (c.x - kx, c.y - ry), (c.x, c.y - ry));
    p.curve_to((c.x + kx, c.y - ry), (c.x + rx, c.y - ky), (c.x + rx, c.y));
    p.close_path();
    p
}

impl Tool for PixelTool {
    fn id(&self) -> &'static str {
        self.id
    }

    fn busy(&self) -> bool {
        self.down
    }

    fn wants_samples(&self) -> bool {
        self.paints()
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        self.now = ev.pos;
        match ev.kind {
            PointerKind::Move => {
                self.hover = Some(ev.pos);
                vec![]
            }
            PointerKind::Down => {
                self.down = true;
                self.start = Some(ev.pos);
                if self.paints() {
                    self.points = vec![[ev.pos.x, ev.pos.y, f64::from(ev.pressure)]];
                    let label = if self.id == ERASER { "Erase" } else { "Brush Stroke" };
                    vec![Action::Begin(label.into()), self.stroke(true)]
                } else if self.id == FILL {
                    self.down = false;
                    let o = opts();
                    vec![Action::Exec("pixel.fill".into(), json!({ "x": ev.pos.x, "y": ev.pos.y, "tolerance": o.tolerance, "opacity": o.opacity }))]
                } else {
                    vec![]
                }
            }
            PointerKind::Drag => {
                if !self.down {
                    return vec![];
                }
                if self.paints() {
                    let far = self.points.last().is_none_or(|l| (l[0] - ev.pos.x).hypot(l[1] - ev.pos.y) * cx.zoom >= 0.5);
                    if far {
                        self.points.push([ev.pos.x, ev.pos.y, f64::from(ev.pressure)]);
                        return vec![self.stroke(true)];
                    }
                }
                vec![]
            }
            PointerKind::Up => {
                if !self.down {
                    return vec![];
                }
                self.down = false;
                if self.paints() {
                    let last = self.points.last().copied();
                    if last.is_none_or(|l| l[0] != ev.pos.x || l[1] != ev.pos.y) {
                        self.points.push([ev.pos.x, ev.pos.y, f64::from(ev.pressure)]);
                    }
                    let out = vec![self.stroke(false), Action::Commit];
                    self.points.clear();
                    out
                } else if let Some(a) = self.start.take() {
                    // A click without a drag clears the selection.
                    if (a.x - ev.pos.x).hypot(a.y - ev.pos.y) * cx.zoom < 3.0 {
                        vec![Action::Exec("pixel.select".into(), json!({ "shape": "clear" }))]
                    } else {
                        vec![Action::Exec("pixel.select".into(), self.select_params(a, ev.pos))]
                    }
                } else {
                    vec![]
                }
            }
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape && self.down {
            self.down = false;
            self.points.clear();
            self.start = None;
            return if self.paints() { vec![Action::Cancel] } else { vec![] };
        }
        vec![]
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let mut out = Vec::new();
        if let Some(m) = cx.doc.pixel_selection {
            let r = Rect::new(m.x0, m.y0, m.x1, m.y1);
            out.push(if m.ellipse { Overlay::Path { path: ellipse_in(r), color: INK, width: 1.0, dashed: true } } else { Overlay::Marquee(r) });
        }
        if !self.paints() && self.down {
            if let Some(a) = self.start {
                let r = Rect::new(a.x.min(self.now.x), a.y.min(self.now.y), a.x.max(self.now.x), a.y.max(self.now.y));
                out.push(if self.id == ELLIPSE { Overlay::Path { path: ellipse_in(r), color: INK, width: 1.0, dashed: true } } else { Overlay::Marquee(r) });
            }
        }
        if self.paints()
            && let Some(h) = self.hover.or(self.down.then_some(self.now))
        {
            let r = (opts().size / 2.0).max(0.5 / cx.zoom.max(1e-6));
            out.push(Overlay::Path { path: circle(h, r), color: INK, width: 1.0, dashed: false });
        }
        out
    }

    fn hover_ended(&mut self, _cx: &ToolContext) {
        self.hover = None;
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    fn options(&self) -> Value {
        let o = opts();
        json!({ "size": o.size, "hardness": o.hardness, "opacity": o.opacity, "tolerance": o.tolerance })
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let (Some(n), mut o) = (value.as_f64(), OPTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)) else { return };
        match key {
            "size" => o.size = n.clamp(1.0, 2000.0),
            "hardness" => o.hardness = n.clamp(0.0, 1.0),
            "opacity" => o.opacity = n.clamp(0.0, 1.0),
            "tolerance" => o.tolerance = n.clamp(0.0, 255.0),
            _ => {}
        }
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "size" => option_check::number(key, value, 1.0, 2000.0),
            "hardness" | "opacity" => option_check::number(key, value, 0.0, 1.0),
            "tolerance" => option_check::number(key, value, 0.0, 255.0),
            _ => Err(option_check::unknown(key)),
        }
    }
}
