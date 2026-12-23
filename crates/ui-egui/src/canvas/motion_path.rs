//! The Motion studio's paths on the canvas: for every object on the page that has a Move, a dashed
//! line from where it sits to where it ends up, an arrowhead, an outline of the object at its end,
//! and a dot where it is at the timeline's playhead. A label says when it moves and how long it
//! takes. A selected object's end point drags on the canvas; the other numbers are edited in the Motion panel.

use craft::ui::runtime::env::Env;
use craft::ui::style::rgba_color;
use egui::{Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

use super::{BrumApp, CanvasSpace};
use crate::studio::Studio;
use craft_geom::Point;

/// Drags the end of a selected object's Move. Returns whether the pointer is on such a drag, so the tool under it
/// leaves the pointer alone.
pub(super) fn drag(app: &mut BrumApp, ui: &mut Ui, space: &CanvasSpace) -> bool {
    if app.ui.studio != Studio::Motion {
        app.ui.motion.path_drag = None;
        return false;
    }
    let (Some(st), Some(page)) = (app.session.active(), crate::panels::motion::active_page(app)) else { return false };
    let ends: Vec<(brum_doc::NodeId, Point, [f64; 2], f64, f64)> = st
        .selection
        .objects
        .iter()
        .filter_map(|id| {
            let anim = st.doc.motion.anims.get(id).filter(|a| a.scene == page)?;
            let u = anim.uses.iter().find(|u| u.effect == brum_doc::motion::Effect::Move)?;
            let c = st.doc.node(*id)?.visual_bounds()?.center();
            Some((*id, c, u.to?, u.start.seconds(), u.duration.seconds()))
        })
        .collect();
    let (pressed, down, at) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos()));
    let Some(at) = at else { return app.ui.motion.path_drag.is_some() };
    let grabbed = ends.iter().find(|(_, c, to, ..)| space.view.to_screen(Point::new(c.x + to[0], c.y + to[1])).distance(at) <= 12.0);
    if app.ui.motion.path_drag.is_none() {
        if grabbed.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if pressed
            && let Some((id, ..)) = grabbed
            && ui.ctx().layer_id_at(at) == Some(ui.layer_id())
        {
            app.ui.motion.path_drag = Some(*id);
        }
    }
    let Some(id) = app.ui.motion.path_drag else { return false };
    let Some((_, c, _, start, duration)) = ends.iter().find(|(i, ..)| *i == id).copied() else {
        app.ui.motion.path_drag = None;
        return false;
    };
    if down {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let p = space.view.to_doc(at);
        app.ui.motion.path_edit = Some((id, [p.x - c.x, p.y - c.y], start, duration));
    } else {
        app.ui.motion.path_drag = None;
        // Each object keeps its own path: only the dragged one changes.
        crate::panels::motion::commit_path(app, false);
    }
    true
}

pub(super) fn show(app: &BrumApp, ui: &mut Ui, space: &CanvasSpace) {
    if app.ui.studio != Studio::Motion {
        return;
    }
    let (Some(st), Some(page)) = (app.session.active(), crate::panels::motion::active_page(app)) else { return };
    let doc = &st.doc;
    let layout = brum_motion::layout(doc);
    let page_start = layout.entries.iter().find(|e| e.artboard == page).map_or(0.0, |e| e.start.seconds());
    let here = app.ui.motion.playhead - page_start;
    let (accent, text, plate) = {
        let env = Env::of(ui);
        let t = env.tokens.tokens();
        (rgba_color(t.color.accent.indicator), rgba_color(t.color.text.normal), rgba_color(t.color.surface.canvas))
    };
    let painter = ui.painter_at(space.view.rect);
    let edit = app.ui.motion.path_edit;
    for (id, anim) in doc.motion.anims.iter().filter(|(_, a)| a.scene == page) {
        let Some(u) = anim.uses.iter().find(|u| u.effect == brum_doc::motion::Effect::Move) else { continue };
        let (Some(doc_to), Some(node)) = (u.to, doc.node(*id)) else { continue };
        let to = match edit { Some((eid, t, ..)) if eid == *id => t, _ => doc_to };
        let Some(b) = node.visual_bounds() else { continue };
        let picked = st.selection.objects.iter().any(|s| s == id);
        let strength = if picked { 1.0 } else { 0.55 };
        let color = accent.gamma_multiply(strength);
        let c = b.center();
        let (s, e) = (space.view.to_screen(c), space.view.to_screen(Point::new(c.x + to[0], c.y + to[1])));
        dashed(&painter, s, e, Stroke::new(2.0, color));
        // Where it ends up.
        let corners = [space.view.to_screen(Point::new(b.x0 + to[0], b.y0 + to[1])), space.view.to_screen(Point::new(b.x1 + to[0], b.y1 + to[1]))];
        painter.rect_stroke(Rect::from_two_pos(corners[0], corners[1]), 0.0, Stroke::new(1.5, color), StrokeKind::Middle);
        arrow_head(&painter, s, e, color);
        if picked {
            // The end point, to drag.
            painter.circle_filled(e, 7.0, color);
            painter.circle_stroke(e, 7.0, Stroke::new(2.0, text));
        }
        // Where it starts, and where it is now.
        painter.circle_filled(s, 4.0, color);
        let t0 = u.start.seconds();
        let t1 = u.start.saturating_add(u.duration).seconds();
        let p = if here <= t0 { 0.0 } else if here >= t1 { 1.0 } else { u.ease.apply((here - t0) / (t1 - t0).max(1e-6)) };
        let now = Pos2::new(s.x + (e.x - s.x) * p as f32, s.y + (e.y - s.y) * p as f32);
        painter.circle_filled(now, 6.0, Color32::TRANSPARENT);
        painter.circle_stroke(now, 6.0, Stroke::new(2.0, text));
        let label = format!("Move {:+.0}, {:+.0} pt · {:.1}–{:.1} s", to[0], to[1], t0, t1);
        let galley = painter.layout_no_wrap(label, FontId::proportional(12.0), text);
        let at = Rect::from_min_size(e + vec2(8.0, -10.0 - galley.size().y), galley.size());
        painter.rect_filled(at.expand(3.0), 3.0, plate);
        painter.galley(at.min, galley, text);
    }
}

fn dashed(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    for shape in Shape::dashed_line(&[a, b], stroke, 8.0, 5.0) {
        painter.add(shape);
    }
}

fn arrow_head(painter: &egui::Painter, from: Pos2, tip: Pos2, color: Color32) {
    let d = (tip - from).normalized();
    if !d.x.is_finite() {
        return;
    }
    let n = vec2(-d.y, d.x);
    let base = tip - d * 12.0;
    painter.add(Shape::convex_polygon(vec![tip, base + n * 6.0, base - n * 6.0], color, Stroke::NONE));
}
