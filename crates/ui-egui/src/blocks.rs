//! Brum's workspace: the canvas runs edge to edge and each panel is a rounded block floating over it, opened from
//! the capsule at the bottom. The dock keeps only the canvas, the tool rail and the timeline. Hosts turn this on
//! with [`crate::services::Services::blocks`].

use std::collections::{BTreeMap, BTreeSet};

use craft::behavior::IconId;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft::theme::Mode;
use craft::ui::layout_components::Stack;
use craft::ui::runtime::env::ThemeScope;
use craft::ui::primitives::IconSpec;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::BrumApp;
use crate::studio::Studio;

pub(crate) const INK: Color32 = Color32::from_rgb(0x2d, 0x28, 0x25);
const PAPER: Color32 = Color32::from_rgb(0xf5, 0xf1, 0xea);
const PISTACHIO: Color32 = Color32::from_rgb(0xd6, 0xd2, 0x5d);
const SKY: Color32 = Color32::from_rgb(0xcf, 0xe8, 0xfa);

const WIDTH: f32 = 292.0;
const MARGIN: f32 = 12.0;
const HEADER: f32 = 44.0;
/// A capsule button's cell.
const CELL: f32 = 40.0;
const TIMELINE: &str = "timeline";

/// Which blocks are open in each studio, and which are folded to their headers.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Blocks {
    #[serde(skip)]
    pub(crate) on: bool,
    open: BTreeMap<String, Vec<String>>,
    collapsed: BTreeSet<String>,
    /// The document name being typed in the navbar.
    #[serde(skip)]
    pub(crate) renaming: Option<String>,
}

fn defaults(studio: Studio) -> &'static [&'static str] {
    match studio {
        Studio::Vector => &["color", "layers"],
        Studio::Pixel => &["pixel", "layers"],
        Studio::Layout => &["pages", "layers"],
        Studio::Motion => &["motion", "layers"],
    }
}

/// The panels the capsule offers in each studio. The Window menu still opens every other one as a block.
fn offered(studio: Studio) -> &'static [&'static str] {
    match studio {
        Studio::Vector => &[
            "color", "swatches", "gradient", "stroke", "brushes", "symbols", "graphicStyles", "appearance", "align", "pathfinder",
            "character", "paragraph", "properties", "layers", "libraries", "history",
        ],
        Studio::Pixel => &["pixel", "layers", "color", "swatches", "navigator", "history"],
        Studio::Layout => &["pages", "styles", "layers", "character", "paragraph", "color", "swatches", "navigator", "history"],
        Studio::Motion => &["motion", "layers", "navigator", "history"],
    }
}

/// The height a block asks for, header and all.
fn height(panel: &str) -> f32 {
    match panel {
        "color" => 300.0,
        "properties" | "appearance" => 420.0,
        "pixel" | "motion" | "styles" | "character" => 440.0,
        "pages" => 340.0,
        "layers" => 260.0,
        _ => 300.0,
    }
}

/// Whether `panel` lives in a block when blocks are on. The rail, toolbars, the canvas, the timeline and the
/// floating panels of plug-ins and libraries stay with the dock.
pub(crate) fn takes(panel: &str) -> bool {
    panel != TIMELINE && crate::state::all_panels().any(|(id, _)| id == panel)
}

fn open_in(app: &BrumApp) -> Vec<String> {
    let studio = app.ui.studio;
    app.ui.blocks.open.get(studio.id()).cloned().unwrap_or_else(|| defaults(studio).iter().map(|p| p.to_string()).collect())
}

pub(crate) fn is_open(ui: &crate::state::UiState, panel: &str) -> bool {
    let studio = ui.studio;
    match ui.blocks.open.get(studio.id()) {
        Some(open) => open.iter().any(|p| p == panel),
        None => defaults(studio).contains(&panel),
    }
}

/// Opens or closes `panel`'s block. A block opened goes first, so it is always in view.
pub(crate) fn set_open(app: &mut BrumApp, panel: &str, open: bool) {
    let mut list = open_in(app);
    list.retain(|p| p != panel);
    if open {
        list.insert(0, panel.to_string());
        app.ui.blocks.collapsed.remove(panel);
    }
    app.ui.blocks.open.insert(app.ui.studio.id().to_string(), list);
}

/// Takes the panel columns out of the dock: their places are the blocks'. Runs before the dock draws.
pub(crate) fn clear_dock(app: &mut BrumApp) {
    app.ui.blocks.on = app.services.blocks;
    if !app.ui.blocks.on {
        return;
    }
    let layout = crate::panel_docking::layout_of(&app.ui);
    let docked: Vec<String> = layout
        .panels()
        .into_iter()
        .filter(|p| takes(p) && crate::panel_docking::floating_window(layout, p).is_none())
        .cloned()
        .collect();
    if docked.is_empty() {
        return;
    }
    let actions = docked.into_iter().map(craft::behavior::dock::Action::close).collect();
    let ctx = app.ui_ctx.clone();
    if let Err(e) = crate::panel_docking::apply(app, ctx.as_ref(), actions) {
        app.status(e);
    }
}

fn label(panel: &str) -> &'static str {
    crate::state::all_panels().find(|(id, _)| *id == panel).map_or("", |(_, label)| label)
}

/// A round button with a drawn mark, for a block's header.
fn mark(ui: &mut Ui, rect: Rect, id: egui::Id, name: &str, draw: impl FnOnce(&egui::Painter, egui::Pos2)) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let fill = if response.hovered() || response.has_focus() { PISTACHIO } else { SKY };
    ui.painter().circle_filled(rect.center(), rect.width() / 2.0, fill);
    draw(ui.painter(), rect.center());
    response.on_hover_text(name).clicked()
}

/// One block: its header, and below it the panel's own body.
fn block(app: &mut BrumApp, ui: &mut Ui, panel: &str, rect: Rect, folded: bool) {
    ui.painter().rect_filled(rect, CornerRadius::same(22), PAPER);
    // Paper on paper: a sky edge tells the block from the canvas.
    ui.painter().rect_stroke(rect, CornerRadius::same(22), Stroke::new(2.0, SKY), StrokeKind::Inside);
    ui.interact(rect, ui.id().with("block"), Sense::click_and_drag());
    let name = crate::i18n::t(label(panel)).to_string();
    ui.painter().text(pos2(rect.left() + 18.0, rect.top() + HEADER / 2.0), Align2::LEFT_CENTER, &name, crate::theme::title(16.0), INK);
    let button = |from_right: f32| Rect::from_center_size(pos2(rect.right() - from_right, rect.top() + HEADER / 2.0), vec2(26.0, 26.0));
    let stroke = Stroke::new(1.6, INK);
    let close = format!("{} {name}", tl!("Close"));
    if mark(ui, button(22.0), ui.id().with("close"), &close, |p, c| {
        p.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
        p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
    }) {
        set_open(app, panel, false);
    }
    let fold = format!("{} {name}", if folded { tl!("Expand") } else { tl!("Collapse") });
    if mark(ui, button(54.0), ui.id().with("fold"), &fold, |p, c| {
        p.line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
        if folded {
            p.line_segment([c + vec2(0.0, -4.0), c + vec2(0.0, 4.0)], stroke);
        }
    }) {
        if folded {
            app.ui.blocks.collapsed.remove(panel);
        } else {
            app.ui.blocks.collapsed.insert(panel.to_string());
        }
    }
    if folded {
        return;
    }
    let body = Rect::from_min_max(pos2(rect.left() + 10.0, rect.top() + HEADER), rect.max - vec2(10.0, 12.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    crate::dock::panel_body(app, &mut child, panel);
}

/// The row of round buttons that opens and closes blocks, centred below the canvas.
fn capsule(app: &mut BrumApp, ctx: &egui::Context, area: Rect) {
    let panels = offered(app.ui.studio);
    let room = area.width() - WIDTH - 2.0 * MARGIN;
    let cell = CELL.min((room - 16.0) / panels.len().max(1) as f32);
    let size = vec2(cell * panels.len() as f32 + 16.0, CELL + 8.0);
    let rect = Rect::from_min_size(pos2(area.left() + (room - size.x) / 2.0, area.bottom() - size.y - MARGIN), size);
    egui::Area::new(egui::Id::new("brum-capsule")).fixed_pos(rect.min).order(egui::Order::Middle).show(ctx, |ui| {
        ui.allocate_exact_size(size, Sense::click_and_drag());
        ui.painter().rect_filled(rect, CornerRadius::same(24), PAPER);
        ui.painter().rect_stroke(rect, CornerRadius::same(24), Stroke::new(2.0, SKY), StrokeKind::Inside);
        for (i, panel) in panels.iter().enumerate() {
            let centre = pos2(rect.left() + 8.0 + cell * (i as f32 + 0.5), rect.center().y);
            let on = is_open(&app.ui, panel);
            // The selected mark grows in and out.
            let shown = ui.ctx().animate_bool_with_time(egui::Id::new(("capsule-on", *panel)), on, 0.2);
            if shown > 0.0 {
                ui.painter().circle_filled(centre, (cell / 2.0 - 2.0) * shown, PISTACHIO);
            }
            let Some((_, _, icon)) = crate::state::rail_panel(panel) else { continue };
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("capsule", *panel))
                    .max_rect(Rect::from_center_size(centre, vec2(30.0, 30.0)))
                    .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            let name = crate::i18n::t(label(panel)).to_string();
            let response = IconButton::new(IconSpec::svg(IconId::new(icon))).label(name.clone()).show(&mut child);
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
            if response.clicked() {
                set_open(app, panel, !on);
            }
        }
    });
}

fn showing(app: &BrumApp) -> bool {
    app.ui.blocks.on && app.ui.screen_mode < 3 && app.session.active().is_some() && crate::panel_docking::panels_shown(app)
}

/// What is left of `area` for the document and the dock: the block column and the capsule keep strips of their own,
/// so neither ever covers the artboard.
pub(crate) fn reserve(app: &BrumApp, area: Rect) -> Rect {
    if !showing(app) {
        return area;
    }
    Rect::from_min_max(area.min, pos2(area.right() - WIDTH - 2.0 * MARGIN, area.bottom() - CELL - 8.0 - 2.0 * MARGIN))
}

/// Draws the open blocks stacked in their column, in the user's order, and the capsule along the bottom. A block is
/// dragged by its title to another place in the stack.
pub(crate) fn show(app: &mut BrumApp, ctx: &egui::Context, area: Rect) {
    if !showing(app) {
        return;
    }
    let list = open_in(app);
    if !list.is_empty() {
        let column = Rect::from_min_max(pos2(area.right() - WIDTH - MARGIN, area.top() + MARGIN), pos2(area.right() - MARGIN, area.bottom() - MARGIN));
        egui::Area::new(egui::Id::unique("brum-blocks")).fixed_pos(column.min).order(egui::Order::Middle).show(ctx, |ui| {
            ui.set_clip_rect(column);
            ui.set_min_size(column.size());
            ui.set_max_size(column.size());
            egui::ScrollArea::vertical()
                .id_salt("brum-blocks-scroll")
                .max_height(column.height())
                .auto_shrink([false, false])
                .scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() })
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, MARGIN);
                    // Where the keyboard is: its block is outlined, and scrolled to when the focus moves.
                    let focus = ui.ctx().memory(|m| m.focused()).and_then(|id| Some((id, ui.ctx().read_response(id)?.rect)));
                    let moved_to = focus.map(|(id, _)| id);
                    let last = egui::Id::unique("brum-blocks-focus");
                    let moved = ui.data(|d| d.get_temp::<Option<egui::Id>>(last)).flatten() != moved_to;
                    ui.data_mut(|d| d.insert_temp(last, moved_to));
                    let mut middles = Vec::new();
                    let mut dropped = None;
                    for panel in &list {
                        let folded = app.ui.blocks.collapsed.contains(panel);
                        let wanted = if folded { HEADER } else { height(panel).min(column.height()) };
                        let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, wanted), Sense::hover());
                        middles.push(rect.center().y);
                        // The title strip left of the two buttons.
                        let grip = Rect::from_min_size(rect.min, vec2(WIDTH - 76.0, HEADER));
                        let handle = ui.interact(grip, ui.id().with(("grip", panel)), Sense::drag());
                        if handle.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        ui.push_id(panel, |ui| {
                            let clip = ui.clip_rect();
                            ui.set_clip_rect(rect.intersect(clip));
                            ui.set_opacity(ui.ctx().animate_bool_with_time(egui::Id::new(("block-in", panel)), true, 0.25));
                            block(app, ui, panel, rect, folded);
                        });
                        if let Some((_, at)) = focus
                            && rect.contains(at.center())
                        {
                            ui.painter().rect_stroke(rect, CornerRadius::same(22), Stroke::new(2.0, INK), StrokeKind::Inside);
                            if moved {
                                ui.scroll_to_rect(at, None);
                            }
                        }
                        if handle.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            ui.painter().rect_stroke(rect, CornerRadius::same(22), Stroke::new(3.0, PISTACHIO), StrokeKind::Inside);
                        }
                        if handle.drag_stopped() {
                            dropped = handle.interact_pointer_pos().map(|at| (panel.clone(), at.y));
                        }
                    }
                    if let Some((panel, y)) = dropped {
                        let from = list.iter().position(|p| *p == panel).unwrap_or(0);
                        let mut order = list.clone();
                        order.remove(from);
                        let to = middles.iter().enumerate().filter(|(i, middle)| *i != from && **middle < y).count();
                        order.insert(to.min(order.len()), panel);
                        app.ui.blocks.open.insert(app.ui.studio.id().to_string(), order);
                    }
                });
        });
    }
    capsule(app, ctx, area);
}

/// The document's name in the navbar: a click (or Enter) turns it into a field, Enter keeps the new name and Escape
/// the old one.
fn name_field(app: &mut BrumApp, ui: &mut Ui, painter: &egui::Painter, place: Rect, title: &str) {
    let field = egui::Id::new("brum-document-name");
    let Some(mut name) = app.ui.blocks.renaming.take() else {
        let response = ui.interact(place, field.with("open"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title}, {}", tl!("Rename"))));
        if response.hovered() || response.has_focus() {
            ui.painter().rect_stroke(place, CornerRadius::same(18), Stroke::new(2.0, SKY), StrokeKind::Inside);
        }
        painter.text(pos2(place.left() + 4.0, place.center().y), Align2::LEFT_CENTER, title, crate::theme::title(20.0), INK);
        if response.on_hover_text(tl!("Rename")).clicked() {
            app.ui.blocks.renaming = Some(title.to_string());
        }
        return;
    };
    ui.painter().rect_stroke(place, CornerRadius::same(18), Stroke::new(2.0, PISTACHIO), StrokeKind::Inside);
    let edit = egui::TextEdit::singleline(&mut name).id(field).font(crate::theme::title(18.0)).frame(egui::Frame::NONE).text_color(INK);
    // A child of its own: placing it in `ui` would move where the workspace below starts.
    let response = ui.new_child(egui::UiBuilder::new().max_rect(place.shrink2(vec2(10.0, 6.0)))).add(edit);
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        return;
    }
    if response.lost_focus() {
        if name.trim() != title
            && !name.trim().is_empty()
            && let Err(e) = crate::shelf::rename_open(app, name.trim())
        {
            app.status(e);
        }
        return;
    }
    // Focus moves to the field once, with the old name selected so typing replaces it.
    if !response.has_focus() {
        response.request_focus();
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field) {
            let all = egui::text::CCursorRange::two(egui::text::CCursor::default(), egui::text::CCursor::new(name.chars().count()));
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), field);
        }
    }
    app.ui.blocks.renaming = Some(name);
}

const BAND: f32 = 76.0;

/// The navbar: a charcoal band with a tab that flows into the canvas, holding the mark and the document's name, then
/// the menus, the studios as pills, and search.
pub(crate) fn navbar(app: &mut BrumApp, ui: &mut Ui) {
    let full = ui.available_rect_before_wrap();
    let (band, _) = ui.allocate_exact_size(vec2(full.width(), BAND), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(band, CornerRadius::ZERO, INK);

    // The tab: flat over the mark, then an S-curve down to the canvas.
    let (flat, curve, lip) = (band.left() + 216.0, 64.0, band.top() + 10.0);
    let edge = |x: f32| {
        let t = ((x - flat) / curve).clamp(0.0, 1.0);
        lip + (band.bottom() - lip) * t * t * (3.0 - 2.0 * t)
    };
    let mut x = band.left();
    while x < flat + curve {
        let next = (x + if x < flat { flat - x } else { 2.0 }).min(flat + curve);
        let points = vec![pos2(x, edge(x)), pos2(next, edge(next)), pos2(next, band.bottom()), pos2(x, band.bottom())];
        painter.add(egui::Shape::convex_polygon(points, PAPER, Stroke::NONE));
        x = next;
    }

    let logo = Rect::from_min_size(pos2(band.left() + 14.0, band.top() + 22.0), vec2(42.0, 42.0));
    let home = crate::menus::home_showing(app);
    let response = ui.interact(logo, ui.id().with("brand"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, home, tl!("Home")));
    let mark_id = egui::Id::new("brum-navbar-mark");
    let texture: egui::TextureHandle = ui.data(|d| d.get_temp(mark_id)).unwrap_or_else(|| {
        let texture = ui.ctx().load_texture("brum-navbar-mark", crate::brand::mark(crate::brand::Mark::Isotype, INK, 128), egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(mark_id, texture.clone()));
        texture
    });
    painter.image(texture.id(), logo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    if response.has_focus() {
        painter.rect_stroke(logo.expand(2.0), CornerRadius::same(10), Stroke::new(2.0, INK), StrokeKind::Outside);
    }
    if response.on_hover_text(tl!("Home")).clicked() {
        app.run("app.home", json!({})).ok();
    }
    let title = if home { tl!("Home").to_string() } else { app.session.active().map(|d| d.title().to_string()).unwrap_or_else(|| "Brum".into()) };
    let words = painter.with_clip_rect(Rect::from_min_max(pos2(logo.right(), band.top()), pos2(flat + 8.0, band.bottom())));
    let place = Rect::from_min_max(pos2(logo.right() + 8.0, band.center().y - 18.0), pos2((flat + 8.0).max(logo.right() + 150.0), band.center().y + 18.0));
    if home {
        words.text(pos2(logo.right() + 12.0, logo.center().y), Align2::LEFT_CENTER, title, crate::theme::title(20.0), INK);
    } else {
        name_field(app, ui, &words, place, &title);
    }

    // Studios and search, from the right edge.
    let mut right = band.right() - 14.0;
    let search = Rect::from_min_size(pos2(right - 40.0, band.center().y - 20.0), vec2(40.0, 40.0));
    if mark(ui, search, ui.id().with("search"), tl!("Search commands"), |p, c| {
        p.circle_stroke(c + vec2(-2.0, -2.0), 6.0, Stroke::new(1.8, INK));
        p.line_segment([c + vec2(2.5, 2.5), c + vec2(8.0, 8.0)], Stroke::new(1.8, INK));
    }) {
        if let Err(e) = app.run("help.commandPalette", json!({})) {
            app.status(e);
        }
    }
    right = search.left() - 10.0;
    let mut chosen = None;
    if !home && crate::local_assets::has(false) {
        let size = vec2(96.0, 40.0);
        let place = Rect::from_min_size(pos2(search.left() - size.x - 8.0, search.top()), size);
        // A child of its own, as for the name field: `ui.put` would move where the workspace below starts.
        let button = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight))).add(egui::Button::new(tl!("Elements")).corner_radius(20).min_size(size));
        let flat = egui::Frame::popup(ui.style()).shadow(egui::Shadow::NONE).corner_radius(20);
        egui::Popup::from_toggle_button_response(&button).frame(flat).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                // The same rule as Home: a few, then by category.
                ui.set_width(392.0);
                let id = egui::Id::new("elements-category");
                let mut chosen: Option<String> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    for category in std::iter::once(None).chain(crate::local_assets::categories(false).into_iter().map(Some)) {
                        let label = category.clone().unwrap_or_else(|| tl!("All").to_string());
                        if ui.add(egui::Button::selectable(chosen == category, label).corner_radius(16)).clicked() {
                            chosen = category;
                        }
                    }
                });
                ui.data_mut(|d| d.insert_temp(id, chosen.clone()));
                let shown = ui.ctx().animate_bool_with_time(id.with(&chosen), true, 0.3);
                ui.multiply_opacity(shown);
                let limit = chosen.is_none().then_some(8);
                crate::local_assets::grid(ui, false, chosen.as_deref(), 4, 92.0, limit);
            });
        });
        right = place.left() - 8.0;
    }
    // Where the names would run into the document's tab, the studios show their marks alone.
    let named: f32 = Studio::ALL.iter().map(|s| painter.layout_no_wrap(tl!(s.label()).to_string(), FontId::proportional(14.0), INK).size().x + 60.0).sum();
    let narrow = right - named < flat + curve;
    for studio in Studio::ALL.into_iter().rev() {
        let on = studio == app.ui.studio && !home;
        let name = tl!(studio.label());
        let galley = painter.layout_no_wrap(name.to_string(), FontId::proportional(14.0), INK);
        let wide = if narrow { 40.0 } else { galley.size().x + 54.0 };
        let rect = Rect::from_min_size(pos2(right - wide, band.center().y - 20.0), vec2(wide, 40.0));
        let response = ui.interact(rect, ui.id().with(("studio", studio.id())), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
        let fill = if on { PISTACHIO } else if response.hovered() { SKY } else { PAPER };
        painter.rect_filled(rect, CornerRadius::same(20), fill);
        if response.has_focus() {
            painter.rect_stroke(rect.expand(3.0), CornerRadius::same(23), Stroke::new(2.0, SKY), StrokeKind::Outside);
        }
        studio_glyph(&painter, studio, pos2(rect.left() + if narrow { 20.0 } else { 24.0 }, rect.center().y));
        if !narrow {
            painter.galley(pos2(rect.left() + 38.0, rect.center().y - galley.size().y / 2.0), galley, INK);
        }
        let response = if narrow { response.on_hover_text(name) } else { response };
        if response.clicked() {
            chosen = Some(studio);
        }
        right = rect.left() - 6.0;
    }
    if let Some(studio) = chosen {
        if app.ui.home.is_some() {
            app.ui.home = None;
        }
        if let Err(e) = crate::studio::switch(app, studio) {
            app.status(e);
        }
    }

    let menus = Rect::from_min_max(pos2(flat + curve, band.center().y - 16.0), pos2(right - 6.0, band.center().y + 16.0));
    if menus.width() > 40.0 && app.services.native_menu.is_none() {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(menus).layout(egui::Layout::left_to_right(egui::Align::Center)));
        match crate::theme::brum_rail_theme() {
            Some(def) => {
                let scope = ThemeScope::new().theme(def).mode(Mode::Dark);
                Stack::new().theme(scope).show(&mut child, |ui, _| crate::chrome::menu_bar(app, ui));
            }
            None => crate::chrome::menu_bar(app, &mut child),
        }
    }
}

/// A small drawing of each studio's work: a curve, pixels, pages, a path in time.
fn studio_glyph(p: &egui::Painter, studio: Studio, c: egui::Pos2) {
    let s = Stroke::new(1.6, INK);
    let square = |at: egui::Pos2, w: f32, h: f32| Rect::from_min_size(at, vec2(w, h));
    match studio {
        Studio::Vector => {
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [c + vec2(-7.0, 5.0), c + vec2(-4.0, -8.0), c + vec2(3.0, 8.0), c + vec2(7.0, -5.0)],
                false,
                Color32::TRANSPARENT,
                s,
            ));
            p.circle_filled(c + vec2(-7.0, 5.0), 2.2, INK);
            p.circle_filled(c + vec2(7.0, -5.0), 2.2, INK);
        }
        Studio::Pixel => {
            for (x, y) in [(-6.0, -6.0), (1.0, -6.0), (-6.0, 1.0)] {
                p.rect_filled(square(c + vec2(x, y), 5.0, 5.0), CornerRadius::same(1), INK);
            }
            p.rect_stroke(square(c + vec2(1.0, 1.0), 5.0, 5.0), CornerRadius::same(1), s, StrokeKind::Inside);
        }
        Studio::Layout => {
            for x in [-7.0, 1.0] {
                p.rect_stroke(square(c + vec2(x, -7.0), 6.0, 14.0), CornerRadius::same(2), s, StrokeKind::Inside);
            }
        }
        Studio::Motion => {
            p.circle_stroke(c + vec2(-4.0, 2.0), 3.5, s);
            p.circle_filled(c + vec2(5.0, -3.0), 3.5, INK);
        }
    }
}

