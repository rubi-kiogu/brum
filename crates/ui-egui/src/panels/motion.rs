//! Motion panel (Window › Motion): one labelled button for each motion, applied to the selected
//! objects on the active page, with three controls (duration, delay, easing) under them; the page's
//! length and transition; the sounds, and the export. Every button runs a `motion.*` command.

use std::{cell::RefCell, rc::Rc};
use brum_doc::motion::{DEFAULT_SCENE, Dir, Ease, Effect, Phase, TransitionKind};
use egui::{Align2, Button, Color32, CornerRadius, FontId, Rect, Sense, Slider, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::BrumApp;

pub const ID: &str = "motion";

/// What the Motion studio keeps while the window is open: the playhead, the controls and the
/// preview. None of it is part of the document or the undo history.
#[derive(Clone)]
pub struct MotionUi {
    /// Seconds from the start of the whole animation.
    pub playhead: f64,
    pub playing: bool,
    /// Where the playhead was when the sound was last kept in step; `None` while silent.
    pub sound_at: Option<f64>,
    /// The object whose Move end is being dragged on the canvas.
    pub path_drag: Option<brum_doc::NodeId>,
    pub looping: bool,
    /// The clock time the last frame advanced the playhead at, while playing.
    pub last: Option<f64>,
    pub phase: Phase,
    pub ease: Ease,
    pub dir: Dir,
    pub duration: f64,
    pub delay: f64,
    /// Move: where the object ends up, from where it is drawn (document points).
    pub to: [f64; 2],
    /// Draw: a pen tip rides the line's head.
    pub pen: bool,
    pub page_secs: f64,
    pub transition: TransitionKind,
    pub transition_secs: f64,
    /// 0: the command's own default size.
    pub export_width: u32,
    /// The last thing a button did, in plain words (also what it could not do).
    pub notice: String,
    /// The preview's texture and what it was drawn for (document, frame, width).
    pub(crate) texture: Option<egui::TextureHandle>,
    pub(crate) drawn: Option<(usize, i64, u32)>,
    /// An export in progress: the job and the format it makes.
    /// Move path being edited (object, ends at, starts at, takes) until the edit is let go.
    pub(crate) path_edit: Option<(brum_doc::NodeId, [f64; 2], f64, f64)>,
    pub(crate) job: Option<(Rc<RefCell<brum_motion::ExportJob>>, &'static str)>,
}

impl Default for MotionUi {
    fn default() -> Self {
        MotionUi {
            playhead: 0.0,
            playing: false,
            sound_at: None,
            path_drag: None,
            looping: true,
            last: None,
            phase: Phase::In,
            ease: Ease::Smooth,
            dir: Dir::Left,
            duration: 0.8,
            delay: 0.0,
            to: [120.0, 0.0],
            pen: false,
            page_secs: DEFAULT_SCENE.seconds(),
            transition: TransitionKind::Fade,
            transition_secs: 0.6,
            export_width: 0,
            notice: String::new(),
            texture: None,
            drawn: None,
            job: None,
            path_edit: None,
        }
    }
}

fn label(effect: Effect) -> &'static str {
    match effect {
        Effect::Typewriter => "Typewriter",
        Effect::Draw => "Draw",
        Effect::Move => "Move",
        Effect::Fade => "Fade",
        Effect::Slide => "Slide",
        Effect::Pop => "Pop",
        Effect::Rise => "Rise",
        Effect::Wipe => "Wipe",
        Effect::Scale => "Scale",
        Effect::Spin => "Spin",
    }
}

/// A motion as a tile: a small drawing of what it does, over its name.
fn preset(ui: &mut Ui, effect: Effect, on: bool) -> egui::Response {
    const INK: Color32 = Color32::from_rgb(0x2d, 0x28, 0x25);
    const PAPER: Color32 = Color32::from_rgb(0xf5, 0xf1, 0xea);
    const GUAVA: Color32 = Color32::from_rgb(0xfe, 0xa9, 0xa4);
    const BUTTER: Color32 = Color32::from_rgb(0xfe, 0xed, 0x9d);
    const COSMIC: Color32 = Color32::from_rgb(0x7b, 0x93, 0xe8);
    let sense = if on { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(72.0, 66.0), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, tl!(label(effect))));
    let tile = Rect::from_min_size(rect.min, vec2(72.0, 46.0));
    let painter = ui.painter();
    let radius = CornerRadius::same(12);
    let fill = if !on { PAPER } else if response.hovered() { COSMIC } else { INK };
    painter.rect(tile, radius, fill, Stroke::new(1.0, INK), StrokeKind::Inside);
    let (a, b) = if on { (GUAVA, BUTTER) } else { (INK, INK) };
    let c = tile.center();
    let at = |x: f32, y: f32| c + vec2(x, y);
    let dot = |x: f32, y: f32, r: f32, colour: Color32| painter.circle_filled(at(x, y), r, colour);
    let ring = |x: f32, y: f32, r: f32| painter.circle_stroke(at(x, y), r, Stroke::new(1.5, a));
    let line = |from: (f32, f32), to: (f32, f32)| painter.line_segment([at(from.0, from.1), at(to.0, to.1)], Stroke::new(2.0, a));
    let arrow = |from: (f32, f32), to: (f32, f32)| painter.arrow(at(from.0, from.1), vec2(to.0 - from.0, to.1 - from.1), Stroke::new(2.0, b));
    match effect {
        Effect::Typewriter => {
            for x in [-18.0, -8.0, 2.0] {
                line((x, 6.0), (x + 6.0, 6.0));
                line((x + 3.0, -8.0), (x + 3.0, 6.0));
            }
            painter.line_segment([at(14.0, -9.0), at(14.0, 8.0)], Stroke::new(2.0, b));
        }
        Effect::Draw => {
            line((-22.0, 8.0), (-10.0, -6.0));
            line((-10.0, -6.0), (2.0, 4.0));
            line((2.0, 4.0), (12.0, -4.0));
            dot(12.0, -4.0, 3.5, b);
        }
        Effect::Move => {
            dot(-18.0, 6.0, 5.0, a);
            arrow((-10.0, 3.0), (10.0, -5.0));
            ring(18.0, -8.0, 5.0);
        }
        Effect::Fade => {
            for (i, r) in [2.0, 3.5, 5.0, 6.5].into_iter().enumerate() {
                dot(-21.0 + 14.0 * i as f32, 0.0, r, a);
            }
        }
        Effect::Slide => {
            arrow((-24.0, 0.0), (-6.0, 0.0));
            painter.rect_filled(Rect::from_center_size(at(10.0, 0.0), vec2(18.0, 18.0)), CornerRadius::same(4), a);
        }
        Effect::Pop => {
            dot(0.0, 0.0, 7.0, a);
            for (x, y) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
                painter.line_segment([at(x * 11.0, y * 11.0), at(x * 17.0, y * 17.0)], Stroke::new(2.0, b));
            }
        }
        Effect::Rise => {
            arrow((-12.0, 12.0), (-12.0, -10.0));
            painter.rect_filled(Rect::from_center_size(at(8.0, -4.0), vec2(20.0, 16.0)), CornerRadius::same(4), a);
        }
        Effect::Wipe => {
            painter.rect_stroke(Rect::from_center_size(c, vec2(44.0, 24.0)), CornerRadius::same(5), Stroke::new(1.5, a), StrokeKind::Inside);
            painter.rect_filled(Rect::from_min_size(at(-22.0, -12.0), vec2(22.0, 24.0)), CornerRadius::same(5), a);
            arrow((2.0, 0.0), (17.0, 0.0));
        }
        Effect::Scale => {
            ring(0.0, 0.0, 16.0);
            dot(0.0, 0.0, 7.0, a);
            arrow((8.0, -8.0), (18.0, -18.0));
        }
        Effect::Spin => {
            let points = (0..=18).map(|i| {
                let t = i as f32 / 18.0 * 4.7;
                at(13.0 * t.cos(), 13.0 * t.sin())
            });
            painter.add(egui::Shape::line(points.collect(), Stroke::new(2.0, a)));
            dot(13.0, 0.0, 4.0, b);
        }
    }
    painter.text(pos2(rect.center().x, rect.max.y - 8.0), Align2::CENTER_CENTER, tl!(label(effect)), FontId::proportional(11.5), INK);
    if response.has_focus() {
        painter.rect_stroke(tile.expand(2.0), radius, Stroke::new(3.0, COSMIC), StrokeKind::Outside);
    }
    response
}

fn phase_label(p: Phase) -> &'static str {
    match p {
        Phase::In => "In",
        Phase::Out => "Out",
        Phase::Loop => "Loop",
    }
}

fn ease_label(e: Ease) -> &'static str {
    match e {
        Ease::Smooth => "Smooth",
        Ease::Snappy => "Snappy",
        Ease::Bounce => "Bounce",
    }
}

fn dir_label(d: Dir) -> &'static str {
    match d {
        Dir::Left => "From left",
        Dir::Right => "From right",
        Dir::Up => "From top",
        Dir::Down => "From bottom",
    }
}

fn kind_label(k: TransitionKind) -> &'static str {
    match k {
        TransitionKind::Fade => "Fade",
        TransitionKind::Slide => "Slide",
        TransitionKind::Wipe => "Wipe",
        TransitionKind::Push => "Push",
    }
}

/// Runs a motion command and keeps its plain-words error in the panel.
pub(crate) fn run(app: &mut BrumApp, id: &str, params: Value) -> Option<Value> {
    match app.run(id, params) {
        Ok(v) => Some(v),
        Err(e) => {
            app.ui.motion.notice = e;
            None
        }
    }
}

fn choice<T: Copy + PartialEq>(ui: &mut Ui, current: &mut T, all: &[T], name: impl Fn(T) -> &'static str) {
    ui.horizontal_wrapped(|ui| {
        for v in all.iter().copied() {
            let on = *current == v;
            if ui.selectable_label(on, tl!(name(v))).clicked() {
                *current = v;
            }
        }
    });
}

/// The page the view is on: the active artboard, else the first.
pub(crate) fn active_page(app: &BrumApp) -> Option<u32> {
    let st = app.session.active()?;
    st.active_artboard.filter(|a| st.doc.artboards.iter().any(|b| b.id == *a)).or_else(|| st.doc.artboards.first().map(|b| b.id))
}

fn page_seconds(app: &BrumApp) -> f64 {
    let Some(page) = active_page(app) else { return DEFAULT_SCENE.seconds() };
    app.session.active().and_then(|st| st.doc.motion.scene(page).map(|s| s.duration.seconds())).unwrap_or(DEFAULT_SCENE.seconds())
}

pub fn show(app: &mut BrumApp, ui: &mut Ui) {
    if app.session.active().is_none() {
        super::empty_state(ui, "sparkles", tl!("No document"), tl!("Open a document to give it motion."));
        return;
    }
    super::palette_visuals::apply(ui);
    let selected = app.session.active().map_or(0, |st| st.selection.objects.len());
    if !ui.input(|i| i.pointer.any_down()) {
        app.ui.motion.page_secs = page_seconds(app);
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(if selected == 0 {
            tl!("Select objects on the page, then choose a motion.").to_string()
        } else {
            crate::i18n::fmt(tl!("{n} selected. A motion acts on the active page only."), &[("n", &selected.to_string())])
        });

        // The motions.
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for e in Effect::ALL {
                let why = brum_motion::unsupported(e);
                let b = preset(ui, e, selected > 0 && why.is_none());
                let b = match why {
                    Some(w) => b.on_disabled_hover_text(tl!(w)),
                    None => b,
                };
                if b.clicked() {
                    chosen = Some(e);
                }
            }
        });

        // The three controls.
        {
            let m = &mut app.ui.motion;
            ui.label(tl!("When"));
            choice(ui, &mut m.phase, &[Phase::In, Phase::Out, Phase::Loop], phase_label);
            ui.label(tl!("Easing"));
            choice(ui, &mut m.ease, &Ease::ALL, ease_label);
            ui.add(Slider::new(&mut m.duration, 0.1..=5.0).text(tl!("Duration (s)")).step_by(0.05));
            ui.add(Slider::new(&mut m.delay, 0.0..=5.0).text(tl!("Delay (s)")).step_by(0.05));
            ui.label(tl!("Direction (Slide and Wipe)"));
            choice(ui, &mut m.dir, &Dir::ALL, dir_label);
            ui.checkbox(&mut m.pen, tl!("Draw with a pen tip"));
            ui.horizontal(|ui| {
                ui.label(tl!("Move by (pt)"));
                ui.add(egui::DragValue::new(&mut m.to[0]).prefix("x ").speed(1.0));
                ui.add(egui::DragValue::new(&mut m.to[1]).prefix("y ").speed(1.0));
            });
        }

        if let Some(effect) = chosen {
            let m = &app.ui.motion;
            let mut p = json!({
                "effect": effect.id(), "phase": m.phase.id(), "delay": m.delay,
                "ease": m.ease.id(), "dir": m.dir.id(),
            });
            // Typewriter takes its length from the text; the others use the Duration slider.
            if effect != Effect::Typewriter {
                p["duration"] = json!(m.duration);
            }
            if effect == Effect::Draw && m.pen {
                p["mode"] = json!("pen");
            }
            if effect == Effect::Move {
                p["to"] = json!(m.to);
            }
            if let Some(v) = run(app, "motion.preset.add", p) {
                let n = v["applied"].as_array().map_or(0, Vec::len);
                let skipped = v["skipped"].as_array().map_or(0, Vec::len);
                let why = v["skipped"][0]["why"].as_str().unwrap_or("").to_string();
                let tmpl = match (n, skipped) {
                    (1, 0) => tl!("{effect} added to 1 object."),
                    (_, 0) => tl!("{effect} added to {n} objects."),
                    (1, _) => tl!("{effect} added to 1 object; {skipped} left out: {why}."),
                    (_, _) => tl!("{effect} added to {n} objects; {skipped} left out: {why}."),
                };
                app.ui.motion.notice =
                    crate::i18n::fmt(tmpl, &[("effect", tl!(label(effect))), ("n", &n.to_string()), ("skipped", &skipped.to_string()), ("why", &why)]);
            }
        }
        move_path_editor(app, ui);
        if crate::panels::palette_visuals::add_enabled(ui, selected > 0, Button::new(tl!("Remove motion from selection"))).clicked()
            && let Some(v) = run(app, "motion.preset.remove", json!({}))
        {
            app.ui.motion.notice = crate::i18n::fmt(tl!("{n} effects removed."), &[("n", &v["removed"].to_string())]);
        }

        ui.separator();
        // The page.
        ui.label(tl!("Page"));
        let length = ui.add(Slider::new(&mut app.ui.motion.page_secs, 0.5..=30.0).text(tl!("Page length (s)")).step_by(0.1));
        if length.drag_stopped() || (length.changed() && !length.dragged()) {
            let secs = app.ui.motion.page_secs;
            run(app, "motion.scene.set", json!({"duration": secs}));
        }
        ui.label(tl!("Transition into this page"));
        let mut kind = None;
        {
            let m = &mut app.ui.motion;
            ui.horizontal_wrapped(|ui| {
                for k in TransitionKind::ALL {
                    if ui.selectable_label(m.transition == k, tl!(kind_label(k))).clicked() {
                        m.transition = k;
                        kind = Some(k.id());
                    }
                }
                if ui.button(tl!("None")).clicked() {
                    kind = Some("none");
                }
            });
            ui.add(Slider::new(&mut m.transition_secs, 0.1..=3.0).text(tl!("Transition (s)")).step_by(0.05));
        }
        if let Some(k) = kind {
            let m = &app.ui.motion;
            let p = json!({"kind": k, "duration": m.transition_secs, "ease": m.ease.id(), "dir": m.dir.id()});
            if run(app, "motion.transition.set", p).is_some() {
                app.ui.motion.notice = crate::i18n::fmt(tl!("Transition: {kind}."), &[("kind", k)]);
            }
        }
        if ui.button(tl!("Apply length and transition to all pages")).clicked()
            && let Some(v) = run(app, "motion.scene.copy", json!({}))
        {
            app.ui.motion.notice = crate::i18n::fmt(tl!("Applied to {n} pages."), &[("n", &v["pages"].to_string())]);
        }

        ui.separator();
        sounds(app, ui);

        ui.separator();
        // Export.
        ui.label(tl!("Export (sound goes in the MP4 only)"));
        let mut format = None;
        ui.horizontal(|ui| {
            if ui.button(tl!("GIF")).clicked() {
                format = Some("gif");
            }
            if ui.button(tl!("MP4")).clicked() {
                format = Some("mp4");
            }
            if ui.button(tl!("WebP")).clicked() {
                format = Some("webp");
            }
            if ui.button(tl!("PNG sequence")).clicked() {
                format = Some("png");
            }
        });
        ui.label(tl!("WebM is not built yet. A PNG sequence is saved as one ZIP of numbered frames."));
        if let Some(f) = format {
            start_export(app, f);
        }
        if let Some((job, fmt)) = app.ui.motion.job.clone() {
            let (done, total) = job.borrow().progress();
            let frac = if total == 0 { 0.0 } else { done as f32 / total as f32 };
            ui.add(egui::ProgressBar::new(frac).text(crate::i18n::fmt(tl!("Making {format}: frame {done} of {total}"), &[("format", &fmt.to_uppercase()), ("done", &done.to_string()), ("total", &total.to_string())])));
            if ui.button(tl!("Cancel export")).clicked() {
                app.ui.motion.job = None;
                app.ui.motion.notice = tl!("Export cancelled. Nothing was saved.").to_string();
            }
        }

        if !app.ui.motion.notice.is_empty() {
            ui.separator();
            ui.label(app.ui.motion.notice.clone());
        }
    });
}

/// Starts an export that runs a few frames each time the window draws, so it can show how far it
/// is and be cancelled. (`motion.export` is the same export in one go, for automation.)
fn start_export(app: &mut BrumApp, format: &'static str) {
    let Some(fmt) = brum_motion::ExportFormat::from_id(format) else { return };
    let Some(doc) = app.session.active().map(|st| st.doc.clone()) else { return };
    let width = app.ui.motion.export_width;
    let opts = brum_motion::ExportOptions { format: fmt, width: (width > 0).then_some(width), fps: None };
    match brum_motion::ExportJob::new(&doc, opts) {
        Ok(job) => {
            app.ui.motion.notice.clear();
            app.ui.motion.job = Some((Rc::new(RefCell::new(job)), format));
        }
        Err(e) => app.ui.motion.notice = format!("Could not make {}: {e}", format.to_uppercase()),
    }
}

/// The animation's sounds: add a file, then place, trim, fade and set the loudness of each.
fn sounds(app: &mut BrumApp, ui: &mut Ui) {
    ui.label(tl!("Sound"));
    let list: Vec<brum_doc::motion::Sound> = app.session.active().map(|st| st.doc.motion.sounds.clone()).unwrap_or_default();
    for (index, s) in list.iter().enumerate() {
        ui.label(crate::i18n::fmt(tl!("{name}, {s} s"), &[("name", &s.name), ("s", &format!("{:.1}", s.seconds))]));
        let mut changed = serde_json::Map::new();
        let mut row = |ui: &mut Ui, label: &str, key: &str, value: f64, max: f64| {
            let mut v = value;
            let l = ui.label(label);
            let r = ui.add(Slider::new(&mut v, 0.0..=max).max_decimals(2)).labelled_by(l.id);
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                changed.insert(key.to_string(), json!(v));
            } else if r.dragged() {
                ui.data_mut(|d| d.insert_temp(r.id, v));
            }
            if r.drag_stopped() && let Some(last) = ui.data(|d| d.get_temp::<f64>(r.id)) {
                changed.insert(key.to_string(), json!(last));
            }
        };
        row(ui, tl!("Starts at (s)"), "start", s.start, 60.0);
        row(ui, tl!("Cut from the beginning (s)"), "trimStart", s.trim_start, s.seconds);
        row(ui, tl!("Cut from the end (s)"), "trimEnd", s.trim_end, s.seconds);
        row(ui, tl!("Fade in (s)"), "fadeIn", s.fade_in, 10.0);
        row(ui, tl!("Fade out (s)"), "fadeOut", s.fade_out, 10.0);
        row(ui, tl!("Volume"), "volume", s.volume, 2.0);
        if !changed.is_empty() {
            changed.insert("index".into(), json!(index));
            run(app, "motion.sound.set", Value::Object(changed));
        }
        if ui.button(tl!("Remove sound")).clicked() {
            run(app, "motion.sound.remove", json!({ "index": index }));
        }
    }
    if ui.button(tl!("Add sound…")).clicked() {
        let request = craft::host::PickRequest::open("sound").filter("Sound", &["wav", "mp3", "m4a", "aac", "ogg"]);
        // The answer comes back when the picker closes.
        let _ = crate::file_asks::ask(app, request, crate::file_asks::Owner::Free, |app, picked| match picked {
            craft::host::Picked::Contents(mut files) if !files.is_empty() => {
                let (name, bytes) = files.swap_remove(0);
                match app.run("motion.sound.add", json!({ "name": name, "dataBase64": brum_format::base64_encode(&bytes) })) {
                    Ok(v) => Ok(v),
                    Err(e) => {
                        app.ui.motion.notice = e.clone();
                        Err(e)
                    }
                }
            }
            craft::host::Picked::Failed(e) => Err(e),
            _ => Err("cancelled".into()),
        });
    }
}

/// Keeps the sound with the timeline: mixes it when play starts and stops it when play stops, or when the
/// playhead jumps.
pub(crate) fn drive_sound(app: &mut BrumApp) {
    let playing = app.ui.motion.playing;
    let at = app.ui.motion.playhead;
    let was = app.ui.motion.sound_at.take();
    if app.services.play_sound.is_none() {
        return;
    }
    let jumped = was.is_some_and(|w| at < w || at - w > 0.5);
    let has_sound = app.session.active().is_some_and(|st| !st.doc.motion.sounds.is_empty());
    if playing && has_sound {
        if was.is_none() || jumped {
            let wav = app.session.active().and_then(|st| mixed_wav(&st.doc));
            if let (Some(play), Some(wav)) = (app.services.play_sound.as_mut(), wav) {
                play(Some((&wav, at)));
            }
        }
        app.ui.motion.sound_at = Some(at);
    } else if was.is_some()
        && let Some(play) = app.services.play_sound.as_mut()
    {
        play(None);
    }
}

fn mixed_wav(doc: &brum_doc::Document) -> Option<Vec<u8>> {
    let total = brum_motion::layout(doc).total.seconds();
    let [left, right] = brum_motion::sound::mix(&doc.motion.sounds, total, &|s| brum_format::base64_decode(&s.data)).ok()?;
    let frames = left.len();
    let mut pcm = Vec::with_capacity(frames * 4);
    for (l, r) in left.iter().zip(&right) {
        for v in [l, r] {
            pcm.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
        }
    }
    let size = u32::try_from(pcm.len()).ok()?;
    let rate = brum_motion::sound::RATE;
    let mut wav = Vec::with_capacity(pcm.len() + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(size + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend_from_slice(&pcm);
    Some(wav)
}

/// Runs the export one step further (called every frame the window draws) and downloads the file
/// when it is done.
pub(crate) fn drive(app: &mut BrumApp, ctx: &egui::Context) {
    let Some((job, format)) = app.ui.motion.job.clone() else { return };
    let step = job.borrow_mut().step(2);
    match step {
        Ok(None) => ctx.request_repaint(),
        Ok(Some(rep)) => {
            app.ui.motion.job = None;
            let name = format!("Animation.{}", brum_motion::ExportFormat::from_id(format).map_or(format, |f| f.extension()));
            let notes = rep.warnings.clone();
            let sent = match app.services.download.as_mut() {
                Some(download) => download(&name, &rep.bytes),
                None => Err("this window cannot save files; run motion.export with a path".to_string()),
            };
            app.ui.motion.notice = match sent {
                Ok(()) => format!(
                    "Downloaded {name}: {} x {} px, {} frames, {:.1} s, {:.1} MB. {}",
                    rep.width,
                    rep.height,
                    rep.frames,
                    rep.seconds,
                    rep.bytes.len() as f64 / 1e6,
                    notes.join(" ")
                ),
                Err(e) => format!("Could not save {name}: {e}"),
            };
        }
        Err(e) => {
            app.ui.motion.job = None;
            app.ui.motion.notice = format!("Could not make {}: {e}", format.to_uppercase());
        }
    }
}

impl std::fmt::Debug for MotionUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MotionUi").field("notice", &self.notice).finish_non_exhaustive()
    }
}

/// The selected objects on the active page that have a Move.
fn selected_moves(app: &BrumApp) -> Vec<(brum_doc::NodeId, brum_doc::motion::Use)> {
    let (Some(st), Some(page)) = (app.session.active(), active_page(app)) else { return Vec::new() };
    st.selection
        .objects
        .iter()
        .filter_map(|id| {
            let anim = st.doc.motion.anims.get(id).filter(|a| a.scene == page)?;
            anim.uses.iter().find(|u| u.effect == Effect::Move).map(|u| (*id, u.clone()))
        })
        .collect()
}

/// Edits the Move of the selection in place: where it ends up, when it starts and how long it
/// takes. The path shows on the page as a dashed line while this is open.
fn move_path_editor(app: &mut BrumApp, ui: &mut Ui) {
    let moves = selected_moves(app);
    let Some((first, u0)) = moves.first().cloned() else {
        app.ui.motion.path_edit = None;
        return;
    };
    let scene = page_seconds(app);
    let doc_vals = (u0.to.unwrap_or([0.0, 0.0]), u0.start.seconds(), u0.duration.seconds());
    let (mut to, mut start, mut dur) = match app.ui.motion.path_edit {
        Some((id, to, s, d)) if id == first => (to, s, d),
        _ => doc_vals,
    };
    ui.separator();
    ui.label(tl!("Move path"));
    ui.label(tl!("Shown on the page as a dashed line from where it sits to where it ends up. The ring is where it is at the playhead."));
    let mut changed = false;
    let mut done = false;
    let mut note = |r: &egui::Response| {
        changed |= r.changed();
        done |= r.drag_stopped() || (r.changed() && !r.dragged()) || r.lost_focus();
    };
    ui.horizontal(|ui| {
        ui.label(tl!("Ends"));
        note(&ui.add(egui::DragValue::new(&mut to[0]).prefix("x ").speed(1.0)));
        note(&ui.add(egui::DragValue::new(&mut to[1]).prefix("y ").speed(1.0)));
    });
    note(&ui.add(Slider::new(&mut start, 0.0..=scene).text(tl!("Starts at (s)")).step_by(0.05)));
    note(&ui.add(Slider::new(&mut dur, 0.1..=scene.max(0.2)).text(tl!("Takes (s)")).step_by(0.05)));
    let mut ease = u0.ease;
    let before = ease;
    choice(ui, &mut ease, &Ease::ALL, ease_label);
    if ease != before {
        let delay = if u0.phase == Phase::Out { (scene - dur - start).max(0.0) } else { start };
        let ids: Vec<u64> = moves.iter().map(|(id, _)| id.0).collect();
        let p = json!({"effect": "move", "phase": u0.phase.id(), "to": to, "delay": delay, "duration": dur, "ease": ease.id(), "ids": ids});
        run(app, "motion.preset.add", p);
        app.ui.motion.path_edit = None;
        return;
    }
    if changed {
        app.ui.motion.path_edit = Some((first, to, start, dur));
    }
    if done && changed {
        commit_path(app, true);
    }
}

/// Sends the Move path being edited (panel or canvas handle) as one undo step, then ends the
/// edit. `all` applies it to every selected object that has a Move, else only to the edited one.
pub(crate) fn commit_path(app: &mut BrumApp, all: bool) {
    let Some((id, to, start, dur)) = app.ui.motion.path_edit.take() else { return };
    let scene = page_seconds(app);
    let moves = selected_moves(app);
    let Some(u0) = moves.iter().find(|(i, _)| *i == id).map(|(_, u)| u.clone()) else { return };
    let delay = if u0.phase == Phase::Out { (scene - dur - start).max(0.0) } else { start };
    let ids: Vec<u64> = if all { moves.iter().map(|(i, _)| i.0).collect() } else { vec![id.0] };
    let p = json!({"effect": "move", "phase": u0.phase.id(), "to": to, "delay": delay, "duration": dur, "ease": u0.ease.id(), "ids": ids});
    run(app, "motion.preset.add", p);
}
