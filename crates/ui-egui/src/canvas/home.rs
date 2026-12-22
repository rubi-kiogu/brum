//! The Home screen (`app.home`; with no document open, unless its preference is off): a new-file
//! card per studio, the projects saved on this device and the kept libraries.

use std::collections::HashMap;

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::{BrumApp, Ui, json};
use crate::shelf::{self, Kind};
use crate::studio::Studio;
use crate::theme::semibold;

mod front;

// The app's eight colours.
const PAPER: Color32 = Color32::from_rgb(0xf5, 0xf1, 0xea);
const INK: Color32 = Color32::from_rgb(0x2d, 0x28, 0x25);
const COSMIC: Color32 = Color32::from_rgb(0x7b, 0x93, 0xe8);
const GUAVA: Color32 = Color32::from_rgb(0xfe, 0xa9, 0xa4);
const PISTACHIO: Color32 = Color32::from_rgb(0xd6, 0xd2, 0x5d);
const SKY: Color32 = Color32::from_rgb(0xcf, 0xe8, 0xfa);
const BUTTER: Color32 = Color32::from_rgb(0xfe, 0xed, 0x9d);

const RADIUS: u8 = 20;
const GAP: f32 = 16.0;

/// What Home remembers between frames.
#[derive(Default)]
pub struct HomeState {
    /// Project pictures by id, with the save they were made for.
    pictures: HashMap<String, (i64, egui::TextureHandle)>,
    logo: Option<egui::TextureHandle>,
    /// The project being renamed and the text typed so far.
    renaming: Option<(String, String)>,
    /// The project or library whose Remove was pressed once.
    removing: Option<String>,
    kind: Kind,
    /// The category shown of templates and of elements; `None` is all.
    filter: [Option<String>; 2],
}

/// What a press on Home asks for, run after drawing.
enum Act {
    New(Studio),
    Template(usize),
    Blank(usize),
    Run(&'static str),
    Back,
    Open(String),
    Rename(String, String),
    Download(String),
    Remove(String),
    Keep(Kind),
    Use(Kind, String),
    Forget(Kind, String),
    Recent(String),
    Recover(String, bool),
    DiscardAll(Vec<String>),
}

pub(crate) fn home(app: &mut BrumApp, ui: &mut Ui, rect: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    child.painter().rect_filled(rect, CornerRadius::ZERO, PAPER);
    child.set_clip_rect(rect);
    let mut acts = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("home")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut child, |ui| {
            let width = (ui.available_width() - 64.0).clamp(280.0, 1120.0);
            let side = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(side);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                    header(app, ui, &mut acts);
                    front::hero(ui, width);
                    ui.add_space(8.0);
                    projects(app, ui, width, &mut acts);
                    unsaved(app, ui, width, &mut acts);
                    ui.add_space(40.0);
                    front::studios(ui, width, &mut acts);
                    ui.add_space(40.0);
                    front::blanks(ui, width, &mut acts);
                    ui.add_space(24.0);
                    ui.add_space(24.0);
                    templates(app, ui, width, &mut acts);
                    elements(app, ui, width);
                    ui.add_space(32.0);
                    libraries(app, ui, width, &mut acts);
                    ui.add_space(48.0);
                });
            });
        });
    for act in acts {
        run(app, act);
    }
}

fn run(app: &mut BrumApp, act: Act) {
    let r = match act {
        Act::New(studio) => new_in(app, studio),
        Act::Template(i) => crate::templates::open(app, i),
        Act::Blank(i) => crate::templates::blank(app, i),
        Act::Run(id) => app.run(id, json!({})).map(|_| ()),
        Act::Back => {
            app.ui.home = None;
            Ok(())
        }
        Act::Open(id) => shelf::open_project(app, &id).map(|_| ()),
        Act::Rename(id, name) => shelf::rename_project(app, &id, &name),
        Act::Download(id) => shelf::download_project(app, &id),
        Act::Remove(id) => shelf::remove_project(app, &id),
        Act::Keep(kind) => shelf::keep_library(app, kind).map(|_| ()),
        Act::Use(kind, id) => shelf::use_library(app, kind, &id),
        Act::Forget(kind, id) => {
            shelf::remove_library(app, kind, &id);
            Ok(())
        }
        Act::Recover(file, discard) => {
            crate::recovery::resolve(app, &file, discard);
            Ok(())
        }
        Act::DiscardAll(files) => {
            files.iter().for_each(|file| crate::recovery::resolve(app, file, true));
            Ok(())
        }
        Act::Recent(path) => crate::io::open_reporting(app, &path).map(|_| ()),
    };
    if let Err(e) = r {
        app.status(e);
    }
}

/// A new document set up for `studio`.
fn new_in(app: &mut BrumApp, studio: Studio) -> Result<(), String> {
    let preset = match studio {
        Studio::Vector => "Web 1920×1080",
        Studio::Pixel => "Web 1920×1080",
        Studio::Layout => "A4",
        Studio::Motion => "",
    };
    if preset.is_empty() {
        // Motion starts upright, the shape of a story.
        app.run("file.new", json!({ "width": 1080, "height": 1920, "units": "Pixels" }))?;
    } else {
        app.run("file.new", json!({ "preset": preset }))?;
    }
    app.run("app.studio", json!({ "studio": studio.id() }))?;
    if studio == Studio::Pixel {
        app.run("pixel.newLayer", json!({}))?;
    }
    app.ui.home = None;
    Ok(())
}

fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(3.0), CornerRadius::same(radius.saturating_add(3)), Stroke::new(3.0, COSMIC), StrokeKind::Outside);
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// A fully rounded button with `label`.
fn pill(ui: &mut Ui, label: &str, fill: Color32, ink: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), semibold(13.0), ink);
    let size = vec2(galley.size().x + 28.0, 34.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if response.hovered() && fill == PAPER { SKY } else { fill };
    ui.painter().rect(rect, CornerRadius::same(17), fill, Stroke::new(1.5, if fill == PAPER { INK } else { fill }), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    focus_ring(ui, &response, rect, 17);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn header(app: &mut BrumApp, ui: &mut Ui, acts: &mut Vec<Act>) {
    let logo = app
        .home_state
        .logo
        .get_or_insert_with(|| ui.ctx().load_texture("home-logo", crate::brand::mark(crate::brand::Mark::Horizontal, INK, 160), egui::TextureOptions::LINEAR))
        .id();
    let open = app.session.active().is_some();
    ui.horizontal(|ui| {
        // The horizontal logo, at its own proportions.
        let (rect, response) = ui.allocate_exact_size(vec2(52.0 * 1548.09 / 587.68, 52.0), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Brum"));
        ui.painter().image(logo, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| front::top_actions(ui, open, acts));
    });
}

fn columns(width: f32, smallest: f32, most: usize) -> (usize, f32) {
    let n = (((width + GAP) / (smallest + GAP)).floor() as usize).clamp(1, most);
    (n, ((width - GAP * (n as f32 - 1.0)) / n as f32).floor())
}

/// A drawing of what each studio does.
fn studio_art(p: &egui::Painter, r: Rect, studio: Studio) {
    let at = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + r.height() * y);
    match studio {
        Studio::Vector => {
            let pts = [at(0.14, 0.72), at(0.3, 0.05), at(0.62, 0.95), at(0.86, 0.3)];
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(4.0, GUAVA)));
            for (a, b) in [(pts[0], pts[1]), (pts[3], pts[2])] {
                p.line_segment([a, b], Stroke::new(1.5, PAPER));
                p.circle_filled(b, 5.0, BUTTER);
            }
            for a in [pts[0], pts[3]] {
                p.rect_filled(Rect::from_center_size(a, Vec2::splat(11.0)), CornerRadius::same(2), PAPER);
            }
        }
        Studio::Pixel => {
            const ROWS: [&str; 6] = ["..aaa...", ".aabbb..", "aabbbbc.", ".abbbccc", "..bbccc.", "....cc.."];
            let cell = (r.height() - 24.0) / 6.0;
            let origin = r.center() - vec2(cell * 4.0, cell * 3.0);
            for (y, row) in ROWS.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    let color = match c {
                        'a' => BUTTER,
                        'b' => GUAVA,
                        'c' => COSMIC,
                        _ => continue,
                    };
                    let min = origin + vec2(x as f32 * cell, y as f32 * cell);
                    p.rect_filled(Rect::from_min_size(min, Vec2::splat(cell - 1.5)), CornerRadius::same(3), color);
                }
            }
        }
        Studio::Layout => {
            let h = r.height() - 28.0;
            let w = h * 0.72;
            for (i, x) in [r.center().x - w - 2.0, r.center().x + 2.0].into_iter().enumerate() {
                let page = Rect::from_min_size(pos2(x, r.top() + 14.0), vec2(w, h));
                p.rect_filled(page, CornerRadius::same(6), PAPER);
                let inner = page.shrink(9.0);
                let top = if i == 0 {
                    p.rect_filled(Rect::from_min_size(inner.min, vec2(inner.width(), h * 0.32)), CornerRadius::same(4), GUAVA);
                    h * 0.32 + 8.0
                } else {
                    p.rect_filled(Rect::from_min_size(inner.min, vec2(inner.width() * 0.75, 7.0)), CornerRadius::same(3), INK);
                    16.0
                };
                let mut y = inner.top() + top;
                while y < inner.bottom() {
                    p.rect_filled(Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 2.5)), CornerRadius::same(1), INK);
                    y += 7.0;
                }
            }
        }
        Studio::Motion => {
            let pts: Vec<Pos2> = (0..=24).map(|i| i as f32 / 24.0).map(|t| at(0.14 + 0.7 * t, 0.75 - 0.5 * (t * std::f32::consts::PI).sin())).collect();
            p.add(Shape::dashed_line(&pts, Stroke::new(1.5, PAPER), 4.0, 4.0));
            p.circle_stroke(at(0.14, 0.75), 9.0, Stroke::new(2.0, GUAVA));
            p.circle_stroke(at(0.49, 0.25), 13.0, Stroke::new(2.0, BUTTER));
            p.circle_filled(at(0.84, 0.75), 18.0, PISTACHIO);
        }
    }
}

/// Pills that choose a category; the chosen one fills. Returns how far the newly chosen list has faded in.
fn filter(app: &mut BrumApp, ui: &mut Ui, which: usize, categories: &[String]) -> f32 {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for category in std::iter::once(None).chain(categories.iter().map(Some)) {
            let chosen = app.home_state.filter.get(which).and_then(Option::as_ref);
            let on = chosen == category;
            let label = category.map_or(tl!("All"), |c| c.as_str());
            let response = pill(ui, label, if on { INK } else { PAPER }, if on { PAPER } else { INK });
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, label));
            if response.clicked()
                && let Some(slot) = app.home_state.filter.get_mut(which)
            {
                *slot = category.cloned();
            }
        }
    });
    let chosen = app.home_state.filter.get(which).cloned().flatten().unwrap_or_default();
    ui.ctx().animate_bool_with_time(egui::Id::new(("home-filter", which, chosen)), true, 0.35)
}

/// The kept templates and the drawn ones, by what they are for.
fn templates(app: &mut BrumApp, ui: &mut Ui, width: f32, acts: &mut Vec<Act>) {
    heading(ui, tl!("Templates"));
    let mut categories = crate::local_assets::categories(true);
    categories.extend(crate::templates::all().map(|t| t.category.to_string()));
    categories.sort();
    categories.dedup();
    let shown = filter(app, ui, 0, &categories);
    let chosen = app.home_state.filter[0].clone();
    let chosen = chosen.as_deref();
    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        ui.add_space((1.0 - shown) * 16.0);
        let (per_row, w) = columns(width, 150.0, 12);
        // "All" is only a taste: one drawn template of each kind. A category shows everything in it.
        if chosen.is_some() {
            crate::local_assets::grid(ui, true, chosen, per_row, w, None);
        }
        let (per_row, w) = columns(width, 200.0, 5);
        let mut list: Vec<(usize, &crate::templates::Template)> = crate::templates::all().enumerate().filter(|(_, t)| chosen.is_none_or(|c| t.category == c)).collect();
        if chosen.is_none() {
            let mut kinds = std::collections::BTreeSet::new();
            list.retain(|(_, t)| kinds.insert(t.category));
            list.truncate(per_row);
        }
        for chunk in list.chunks(per_row) {
            ui.horizontal(|ui| {
                for (index, t) in chunk {
                    let (card, response) = ui.allocate_exact_size(vec2(w, 252.0), Sense::click());
                    if ui.is_rect_visible(card) {
                        drawing(ui, t, card, &response);
                    }
                    if response.clicked() {
                        acts.push(Act::Template(*index));
                    }
                }
            });
        }
    });
    ui.add_space(24.0);
}

/// One drawn template's card: its page at true proportions, its name and size.
fn drawing(ui: &Ui, t: &crate::templates::Template, card: Rect, response: &Response) {
    use crate::templates::Part;
    let w = card.width();
    let art = 190.0;
                let name = tl!(t.name);
                let size = &t.page;
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}, {}", size.size)));
                // No card behind it: the page itself lifts under the pointer.
                let near = ui.ctx().animate_bool_with_time(response.id, response.hovered() || response.has_focus(), 0.18);
                let room = Vec2::new(w - 36.0, art - 24.0);
                let scale = (room.x / size.width).min(room.y / size.height);
                let page = Rect::from_center_size(card.min + vec2(w / 2.0, 8.0 + art / 2.0 - 6.0 * near), vec2(size.width, size.height) * scale * (1.0 + 0.04 * near));
                let painter = ui.painter().with_clip_rect(page.intersect(ui.clip_rect()));
                painter.rect_filled(page, CornerRadius::ZERO, PAPER);
                let at = |x: f32, y: f32| page.min + vec2(x * page.width(), y * page.height());
                for part in (t.parts)() {
                    match part {
                        Part::Box(x, y, pw, ph, c) => {
                            painter.rect_filled(Rect::from_min_max(at(x, y), at(x + pw, y + ph)), CornerRadius::ZERO, hex(c).unwrap_or(INK));
                        }
                        Part::Dot(x, y, pw, ph, c) => {
                            let r = Rect::from_min_max(at(x, y), at(x + pw, y + ph));
                            painter.add(egui::epaint::EllipseShape::filled(r.center(), r.size() / 2.0, hex(c).unwrap_or(INK)));
                        }
                        Part::Rounded(x, y, pw, ph, c, radius) => {
                            let r = Rect::from_min_max(at(x, y), at(x + pw, y + ph));
                            painter.rect_filled(r, CornerRadius::same((radius * r.width()).min(255.0) as u8), hex(c).unwrap_or(INK));
                        }
                        Part::Centred(x, y, size, tracking, words, c) => {
                            let size = (size * page.width()).max(2.0);
                            let mut job = egui::text::LayoutJob::simple_singleline(words.to_string(), crate::theme::title(size), hex(c).unwrap_or(INK));
                            if let Some(section) = job.sections.first_mut() {
                                section.format.extra_letter_spacing = size * tracking as f32 / 1000.0;
                            }
                            let galley = painter.layout_job(job);
                            let corner = at(x, y) + vec2(-galley.size().x / 2.0, size * 0.25 - galley.size().y);
                            painter.galley(corner, galley, INK);
                        }
                        Part::Words(x, y, size, words, c) => {
                            let size = (size * page.width()).max(2.0);
                            painter.text(at(x, y) + vec2(0.0, size * 0.25), egui::Align2::LEFT_BOTTOM, words, crate::theme::title(size), hex(c).unwrap_or(INK));
                        }
                    }
                }
                ui.painter().text(card.min + vec2(18.0, art + 22.0), egui::Align2::LEFT_CENTER, name, crate::theme::title(15.0), INK);
                ui.painter().text(card.min + vec2(18.0, art + 44.0), egui::Align2::LEFT_CENTER, size.size, FontId::proportional(13.0), INK);
                focus_ring(ui, &response, card, RADIUS);
}

fn elements(app: &mut BrumApp, ui: &mut Ui, width: f32) {
    if !crate::local_assets::has(false) {
        return;
    }
    heading(ui, tl!("Elements"));
    let shown = filter(app, ui, 1, &crate::local_assets::categories(false));
    let chosen = app.home_state.filter[1].clone();
    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        let (per_row, w) = columns(width, 110.0, 12);
        // "All" is one row taken from across the categories.
        let limit = chosen.is_none().then_some(per_row);
        crate::local_assets::grid(ui, false, chosen.as_deref(), per_row, w, limit);
        if chosen.is_none() {
            ui.label(egui::RichText::new(tl!("Choose a category to see the rest.")).font(FontId::proportional(13.0)).color(INK));
        }
    });
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(crate::theme::title(22.0)).color(INK));
}

/// An empty area that says what to do next.
fn empty(ui: &mut Ui, width: f32, title: &str, line: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 104.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), SKY);
    ui.painter().text(rect.center() - vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, title, semibold(16.0), INK);
    ui.painter().text(rect.center() + vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, line, FontId::proportional(13.0), INK);
}

fn ago(then: i64) -> String {
    let s = (shelf::now() - then).max(0);
    match s {
        0..60 => tl!("just now").to_string(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86_400 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}

fn picture(app: &mut BrumApp, ui: &Ui, id: &str, updated: i64) -> Option<(egui::TextureId, Vec2)> {
    if app.home_state.pictures.get(id).is_none_or(|(at, _)| *at != updated) {
        let png = shelf::thumbnail(app, id)?;
        let img = image::load_from_memory(&png).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let texture = ui.ctx().load_texture(format!("home-{id}"), color, egui::TextureOptions::LINEAR);
        app.home_state.pictures.insert(id.to_string(), (updated, texture));
    }
    app.home_state.pictures.get(id).map(|(_, t)| (t.id(), t.size_vec2()))
}

/// Work left unsaved by an earlier visit: it stays until recovered or discarded.
fn unsaved(app: &mut BrumApp, ui: &mut Ui, width: f32, acts: &mut Vec<Act>) {
    let waiting = crate::recovery::waiting(app);
    if waiting.is_empty() {
        return;
    }
    // One slim line per unsaved file, so recovering never pushes the page's own things out of sight.
    ui.spacing_mut().item_spacing.y = 8.0;
    for (copy, files) in &waiting {
        let title = copy["title"].as_str().unwrap_or_default();
        let newest = files.first().cloned().unwrap_or_default();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 48.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(24), BUTTER);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(22.0, 7.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        inner.spacing_mut().item_spacing.x = 8.0;
        if remove_pill(app, &mut inner, &newest, tl!("Discard"), tl!("Confirm discard")) {
            acts.push(Act::DiscardAll(files.clone()));
        }
        if pill(&mut inner, tl!("Recover"), COSMIC, PAPER).clicked() {
            acts.push(Act::Recover(newest.clone(), false));
        }
        let when = copy["saved"].as_i64().map(ago).unwrap_or_default();
        let line = format!("{} {title}, {when}", tl!("Unsaved:"));
        inner.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(line).font(semibold(14.0)).color(INK)).truncate());
        });
    }
}

fn projects(app: &mut BrumApp, ui: &mut Ui, width: f32, acts: &mut Vec<Act>) {
    let saved = shelf::projects(app);
    let web = crate::io::is_web(app);
    ui.horizontal(|ui| {
        heading(ui, tl!("Your work"));
        if app.session.active().is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill(ui, tl!("Save open document"), PISTACHIO, INK).clicked() {
                    acts.push(Act::Run("app.project.save"));
                }
            });
        }
    });
    let recent: Vec<String> = crate::io::recent_files(app).iter().take(8).cloned().collect();
    if saved.is_empty() && recent.is_empty() {
        empty(ui, width, tl!("Nothing saved yet"), tl!("Start a file above, then choose Save. It stays on this device."));
        return;
    }
    let (_, w) = columns(width, 240.0, 4);
    ui.horizontal_wrapped(|ui| {
        for project in &saved {
            ui.allocate_ui(vec2(w, 246.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    let (rect, response) = ui.allocate_exact_size(vec2(w, 156.0), Sense::click());
                    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), if response.hovered() { BUTTER } else { SKY });
                    if let Some((texture, size)) = picture(app, ui, &project.id, project.updated) {
                        let room = rect.shrink(14.0);
                        let scale = (room.width() / size.x).min(room.height() / size.y);
                        let shown = Rect::from_center_size(room.center(), size * scale);
                        ui.painter().image(texture, shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    let label = format!("{} {}", tl!("Open"), project.name);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                    focus_ring(ui, &response, rect, RADIUS);
                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        acts.push(Act::Open(project.id.clone()));
                    }
                    match app.home_state.renaming.take() {
                        Some((id, mut text)) if id == project.id => {
                            let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(w - 12.0).font(semibold(14.0)));
                            edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, tl!("Project name")));
                            if edit.lost_focus() {
                                if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                    acts.push(Act::Rename(id, text));
                                }
                            } else {
                                edit.request_focus();
                                app.home_state.renaming = Some((id, text));
                            }
                        }
                        other => {
                            app.home_state.renaming = other;
                            ui.add(egui::Label::new(egui::RichText::new(&project.name).font(semibold(14.0)).color(INK)).truncate());
                        }
                    }
                    let studio = Studio::from_id(&project.studio).unwrap_or_default();
                    ui.label(egui::RichText::new(format!("{}, {}", tl!(studio.label()), ago(project.updated))).size(12.0).color(INK));
                    ui.horizontal(|ui| {
                        if pill(ui, tl!("Rename"), PAPER, INK).clicked() {
                            app.home_state.renaming = Some((project.id.clone(), project.name.clone()));
                        }
                        if web && pill(ui, tl!("Download"), PAPER, INK).clicked() {
                            acts.push(Act::Download(project.id.clone()));
                        }
                        if remove_pill(app, ui, &project.id, tl!("Remove"), tl!("Confirm remove")) {
                            acts.push(Act::Remove(project.id.clone()));
                        }
                    });
                });
            });
        }
    });
    if !recent.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for path in recent {
                let name = std::path::Path::new(&path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                if pill(ui, &name, PAPER, INK).on_hover_text(&path).clicked() {
                    acts.push(Act::Recent(path));
                }
            }
        });
    }
}

/// Remove asks once more before it removes.
fn remove_pill(app: &mut BrumApp, ui: &mut Ui, id: &str, label: &str, confirm: &str) -> bool {
    let armed = app.home_state.removing.as_deref() == Some(id);
    let response = if armed { pill(ui, confirm, GUAVA, INK) } else { pill(ui, label, PAPER, INK) };
    if response.clicked() {
        app.home_state.removing = (!armed).then(|| id.to_string());
        return armed;
    }
    if armed && (response.lost_focus() || response.clicked_elsewhere()) {
        app.home_state.removing = None;
    }
    false
}

fn libraries(app: &mut BrumApp, ui: &mut Ui, width: f32, acts: &mut Vec<Act>) {
    let kind = app.home_state.kind;
    heading(ui, tl!("Your libraries"));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for k in Kind::ALL {
            let on = k == kind;
            let response = pill(ui, tl!(k.label()), if on { INK } else { PAPER }, if on { PAPER } else { INK });
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, tl!(k.label())));
            if response.clicked() {
                app.home_state.kind = k;
            }
        }
        if app.session.active().is_some() && pill(ui, tl!("Keep from open document"), PISTACHIO, INK).clicked() {
            acts.push(Act::Keep(kind));
        }
    });
    let saved = shelf::libraries(app, kind);
    if saved.is_empty() {
        empty(ui, width, tl!("No libraries kept yet"), tl!("Open a document, then choose Keep from open document to reuse its items anywhere."));
        return;
    }
    let (_, w) = columns(width, 240.0, 4);
    ui.horizontal_wrapped(|ui| {
        for library in &saved {
            ui.allocate_ui(vec2(w, 204.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 112.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), SKY);
                    library_art(&ui.painter().with_clip_rect(rect), rect, kind, library);
                    let line = format!("{}, {} items", library.name, library.count);
                    ui.add(egui::Label::new(egui::RichText::new(line).font(semibold(14.0)).color(INK)).truncate()).on_hover_text(library.items.join(", "));
                    ui.horizontal(|ui| {
                        if pill(ui, tl!("Add to document"), COSMIC, PAPER).clicked() {
                            acts.push(Act::Use(kind, library.id.clone()));
                        }
                        if remove_pill(app, ui, &library.id, tl!("Remove"), tl!("Confirm remove")) {
                            acts.push(Act::Forget(kind, library.id.clone()));
                        }
                    });
                });
            });
        }
    });
}

fn hex(s: &str) -> Option<Color32> {
    let v = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    let [_, r, g, b] = v.to_be_bytes();
    Some(Color32::from_rgb(r, g, b))
}

/// A picture of a library: its colours, or a mark per item with the item's name.
fn library_art(p: &egui::Painter, r: Rect, kind: Kind, library: &shelf::SavedLibrary) {
    let colors: Vec<Color32> = library.colors.iter().filter_map(|c| hex(c)).collect();
    if matches!(kind, Kind::Swatches | Kind::Styles) && !colors.is_empty() {
        for (i, color) in colors.iter().take(12).enumerate() {
            let at = r.min + vec2(30.0 + (i % 6) as f32 * ((r.width() - 60.0) / 5.0), 36.0 + (i / 6) as f32 * 40.0);
            p.circle(at, 15.0, *color, Stroke::new(1.5, INK));
        }
        return;
    }
    for (i, name) in library.items.iter().take(3).enumerate() {
        let y = r.top() + 26.0 + i as f32 * 30.0;
        let x = r.left() + 18.0;
        if kind == Kind::Brushes {
            let pts: Vec<Pos2> = (0..=16).map(|s| s as f32 / 16.0).map(|t| pos2(x + 70.0 * t, y - 6.0 * (t * std::f32::consts::TAU).sin())).collect();
            p.add(Shape::line(pts, Stroke::new(2.0 + i as f32 * 2.0, INK)));
        } else {
            p.circle_filled(pos2(x + 35.0, y), 10.0, INK);
        }
        p.text(pos2(x + 84.0, y), egui::Align2::LEFT_CENTER, name, FontId::proportional(12.0), INK);
    }
}
