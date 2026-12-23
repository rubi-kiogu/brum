//! Timeline panel (Window › Timeline): a preview of the animation, the play controls and a
//! strip that shows the pages in time, the transitions and each animated object's effects, with a
//! playhead you can drag or move with the arrow keys. The playhead and playback are view state: they
//! are not part of the document and never an undo step.

use std::sync::Arc;

use craft::ui::runtime::env::Env;
use craft::ui::style::rgba_color;
use egui::load::SizedTexture;
use egui::{Align2, FontId, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, vec2};

use crate::BrumApp;

pub const ID: &str = "timeline";

const PAGE_ROW: f32 = 24.0;
const OBJECT_ROW: f32 = 18.0;
/// The most object rows the strip lists; the rest are counted.
const MAX_ROWS: usize = 12;
/// The widest the preview is drawn, in points.
const PREVIEW_MAX: f32 = 480.0;
/// Room the transport and the page strip need under the preview.
const CONTROLS_HEIGHT: f32 = 150.0;
const MIN_PREVIEW_HEIGHT: f32 = 80.0;

pub fn show(app: &mut BrumApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else {
        super::empty_state(ui, "history", tl!("No document"), tl!("Open a document to see its timeline."));
        return;
    };
    let doc = Arc::clone(&st.doc);
    super::palette_visuals::apply(ui);
    if doc.artboards.is_empty() {
        super::empty_state(ui, "history", tl!("No pages"), tl!("Add a page to animate it."));
        return;
    }
    let layout = brum_motion::layout(&doc);
    let total = layout.total.seconds().max(0.1);
    let fps = f64::from(doc.motion.fps.max(1));

    // Playback: the playhead follows the clock while playing.
    let now = ui.input(|i| i.time);
    {
        let m = &mut app.ui.motion;
        if m.playing {
            if let Some(last) = m.last {
                m.playhead += (now - last).max(0.0);
            }
            m.last = Some(now);
            if m.playhead >= total {
                if m.looping {
                    m.playhead %= total;
                } else {
                    m.playhead = total;
                    m.playing = false;
                    m.last = None;
                }
            }
            ui.ctx().request_repaint();
        } else {
            m.last = None;
        }
        m.playhead = m.playhead.clamp(0.0, total);
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        preview(app, ui, &doc, &layout, fps);

        // Transport.
        let m = &mut app.ui.motion;
        ui.horizontal_wrapped(|ui| {
            if ui.button(if m.playing { tl!("Pause") } else { tl!("Play") }).clicked() {
                if !m.playing && m.playhead >= total - 1e-6 {
                    m.playhead = 0.0;
                }
                m.playing = !m.playing;
                m.last = None;
            }
            if ui.button(tl!("To start")).clicked() {
                m.playhead = 0.0;
            }
            ui.checkbox(&mut m.looping, tl!("Loop"));
            ui.label(format!("{:.2} / {:.2} s", m.playhead, total));
        });
        ui.label(tl!("Sounds are added in the Motion panel and play with the preview."));

        strip(app, ui, &doc, &layout, total, fps);
    });
}

fn preview(app: &mut BrumApp, ui: &mut Ui, doc: &Arc<brum_doc::Document>, layout: &brum_motion::Layout, fps: f64) {
    // Fit the preview in what is left above the controls, so a short, wide panel still shows them.
    let avail = ui.available_width().clamp(120.0, PREVIEW_MAX);
    let (w0, h0) = brum_motion::export_size(doc, avail.round() as u32);
    let room = (ui.available_height() - CONTROLS_HEIGHT).max(MIN_PREVIEW_HEIGHT);
    let fit = if h0 as f32 > room { room / h0 as f32 } else { 1.0 };
    let (w, h) = brum_motion::export_size(doc, ((w0 as f32 * fit).round() as u32).max(2));
    let frame = (app.ui.motion.playhead * fps).round() as i64;
    let key = (Arc::as_ptr(doc) as usize, frame, w);
    if app.ui.motion.drawn != Some(key) || app.ui.motion.texture.is_none() {
        let mut r = brum_render::Renderer::new();
        let f = brum_motion::frame_at(&mut r, doc, layout, craft_time::Tick::from_seconds_f64(frame as f64 / fps), w, h);
        let img = egui::ColorImage::from_rgba_unmultiplied([f.width as usize, f.height as usize], &f.rgba);
        match &mut app.ui.motion.texture {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => app.ui.motion.texture = Some(ui.ctx().load_texture("motion-preview", img, egui::TextureOptions::LINEAR)),
        }
        app.ui.motion.drawn = Some(key);
    }
    if let Some(t) = &app.ui.motion.texture {
        let size = vec2(w as f32, h as f32);
        let r = ui.image(SizedTexture::new(t.id(), size));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, tl!("Animation preview")));
    }
}

fn strip(app: &mut BrumApp, ui: &mut Ui, doc: &Arc<brum_doc::Document>, layout: &brum_motion::Layout, total: f64, fps: f64) {
    let (accent, track, line, ink_on_accent) = {
        let env = Env::of(ui);
        let t = env.tokens.tokens();
        (rgba_color(t.color.accent.fill), rgba_color(t.color.surface.canvas), rgba_color(t.color.line.border), rgba_color(t.color.text.on_accent_fill))
    };
    let text = ui.visuals().text_color();

    // The page under the playhead lists its objects.
    let at = craft_time::Tick::from_seconds_f64(app.ui.motion.playhead);
    let here = layout.locate(at).map(|(i, _)| layout.entries[i]);
    // One row for each effect, so two effects on one object do not draw over each other.
    let objects: Vec<(brum_doc::NodeId, brum_doc::motion::Use)> = here
        .map(|e| {
            doc.motion.anims.iter().filter(|(_, a)| a.scene == e.artboard).flat_map(|(id, a)| a.uses.iter().map(|u| (*id, u.clone()))).collect()
        })
        .unwrap_or_default();
    let shown = objects.len().min(MAX_ROWS);
    let height = PAGE_ROW + OBJECT_ROW * shown as f32 + if objects.len() > shown { OBJECT_ROW } else { 0.0 } + 6.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    let x_of = |secs: f64| rect.left() + (secs / total) as f32 * rect.width();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, track);

    // Pages and their transitions.
    for e in &layout.entries {
        let r = Rect::from_min_max(Pos2::new(x_of(e.start.seconds()), rect.top()), Pos2::new(x_of(e.start.saturating_add(e.duration).seconds()), rect.top() + PAGE_ROW));
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, line), StrokeKind::Inside);
        if let Some(t) = e.transition {
            let span = t.duration.min(e.duration).seconds();
            let band = Rect::from_min_max(r.min, Pos2::new(x_of(e.start.seconds() + span), r.bottom()));
            painter.rect_filled(band, 0.0, accent.gamma_multiply(0.35));
        }
        let name = doc.artboards.iter().find(|b| b.id == e.artboard).map_or("", |b| b.name.as_str());
        painter.text(r.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.0), text);
    }

    // Each animated object's effects.
    for (row, (id, u)) in objects.iter().take(shown).enumerate() {
        let top = rect.top() + PAGE_ROW + OBJECT_ROW * row as f32;
        let page_start = here.map_or(0.0, |e| e.start.seconds());
        let name = doc.node(*id).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", id.0));
        let (a, b) = (page_start + u.start.seconds(), page_start + u.start.saturating_add(u.duration).seconds());
        let bar = Rect::from_min_max(Pos2::new(x_of(a), top + 2.0), Pos2::new(x_of(b).max(x_of(a) + 3.0), top + OBJECT_ROW - 2.0));
        painter.rect_filled(bar, 3.0, accent);
        let label = format!("{name}: {} · {:.1}–{:.1} s", u.effect.id(), u.start.seconds(), u.start.saturating_add(u.duration).seconds());
        painter.with_clip_rect(bar).text(bar.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(11.0), ink_on_accent);
    }
    if objects.len() > shown {
        let top = rect.top() + PAGE_ROW + OBJECT_ROW * shown as f32;
        painter.text(
            Pos2::new(rect.left() + 4.0, top + OBJECT_ROW / 2.0),
            Align2::LEFT_CENTER,
            crate::i18n::fmt(tl!("+{n} more"), &[("n", &(objects.len() - shown).to_string())]),
            FontId::proportional(11.0),
            text,
        );
    }

    // The playhead.
    let x = x_of(app.ui.motion.playhead);
    painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(2.0, accent));
    painter.add(Shape::convex_polygon(
        vec![Pos2::new(x - 5.0, rect.top()), Pos2::new(x + 5.0, rect.top()), Pos2::new(x, rect.top() + 7.0)],
        accent,
        Stroke::NONE,
    ));
    if resp.has_focus() {
        painter.rect_stroke(rect, 0.0, Stroke::new(2.0, accent), StrokeKind::Inside);
    }

    // Dragging or clicking moves the playhead; the keys move it when the strip has focus.
    if resp.clicked() || resp.dragged() {
        resp.request_focus();
        if let Some(p) = resp.interact_pointer_pos() {
            app.ui.motion.playhead = (f64::from((p.x - rect.left()) / rect.width()) * total).clamp(0.0, total);
            app.ui.motion.playing = false;
        }
    }
    if resp.has_focus() {
        let (left, right, home, end, space) =
            ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight), i.key_pressed(Key::Home), i.key_pressed(Key::End), i.key_pressed(Key::Space)));
        let m = &mut app.ui.motion;
        if left {
            m.playhead = (m.playhead - 1.0 / fps).max(0.0);
        }
        if right {
            m.playhead = (m.playhead + 1.0 / fps).min(total);
        }
        if home {
            m.playhead = 0.0;
        }
        if end {
            m.playhead = total;
        }
        if space {
            m.playing = !m.playing;
            m.last = None;
        }
    }
    let value = app.ui.motion.playhead;
    resp.widget_info(|| egui::WidgetInfo::slider(true, value, tl!("Playhead (seconds)")));
}
