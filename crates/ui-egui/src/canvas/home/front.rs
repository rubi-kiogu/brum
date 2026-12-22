//! The top of Home: a charcoal board with one large line and real work scattered beside it, the studios as a large
//! type index, and the blank sizes standing on one baseline at their true relative scale.

use egui::{Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, Vec2, pos2, vec2};

use super::{Act, BUTTER, COSMIC, GUAVA, INK, PAPER, PISTACHIO, SKY, Ui, focus_ring, pill, studio_art};
use crate::studio::Studio;
use crate::theme::{semibold, title};

/// Where each picture of the scatter rests (centre, as fractions of the board), its tilt and how far it follows the
/// pointer.
const SPOTS: [(f32, f32, f32, f32); 5] = [(0.62, 0.64, -0.16, 10.0), (0.71, 0.34, 0.08, 18.0), (0.79, 0.67, -0.05, 26.0), (0.87, 0.34, 0.13, 14.0), (0.92, 0.69, -0.10, 22.0)];

/// The share of the entrance done, eased, for something that starts `delay` seconds in.
fn entrance(ui: &Ui, delay: f32) -> f32 {
    let id = egui::Id::new("home-born");
    let now = ui.input(|i| i.time);
    let born = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    let t = (((now - born) as f32 - delay) / 0.7).clamp(0.0, 1.0);
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    1.0 - (1.0 - t).powi(3)
}

pub(super) fn hero(ui: &mut Ui, width: f32) {
    let wide = width >= 760.0;
    let height = if wide { (width * 0.46).clamp(380.0, 520.0) } else { 300.0 };
    let (board, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter().with_clip_rect(board.intersect(ui.clip_rect()));
    painter.rect_filled(board, CornerRadius::same(36), INK);

    let size = (width * 0.075).clamp(40.0, 96.0);
    let lines = [(tl!("What are"), PAPER), (tl!("we making"), PAPER), (tl!("today?"), BUTTER)];
    let top = board.center().y - size * 1.5;
    for (i, (line, colour)) in lines.into_iter().enumerate() {
        let t = entrance(ui, i as f32 * 0.09);
        // Each line rises into place from behind the one below it.
        let at = pos2(board.left() + width * 0.045, top + i as f32 * size * 0.98 + (1.0 - t) * size * 0.8);
        let window = Rect::from_min_size(pos2(board.left(), top + i as f32 * size * 0.98 - size * 0.1), vec2(width, size * 1.18));
        painter.with_clip_rect(window.intersect(painter.clip_rect())).text(at, egui::Align2::LEFT_TOP, line, title(size), colour);
    }
    if wide {
        scatter(ui, board, &painter);
    }
}

/// Up to five of the templates kept on this machine, tilted, straightening under the pointer and opening on a press.
fn scatter(ui: &mut Ui, board: Rect, painter: &egui::Painter) {
    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| board.contains(*p));
    let drift = pointer.map_or(Vec2::ZERO, |p| (p - board.center()) / board.size());
    let drift = vec2(
        ui.ctx().animate_value_with_time(egui::Id::new("home-drift-x"), drift.x, 0.35),
        ui.ctx().animate_value_with_time(egui::Id::new("home-drift-y"), drift.y, 0.35),
    );
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let tall = (board.height() * 0.5).min(board.width() * 0.19);
    for (i, card) in crate::local_assets::cards(ui.ctx(), SPOTS.len()).into_iter().enumerate() {
        let Some(&(x, y, tilt, depth)) = SPOTS.get(i) else { break };
        let t = entrance(ui, 0.2 + i as f32 * 0.08);
        let shape = vec2(tall * card.aspect, tall);
        let home = pos2(board.left() + board.width() * x, board.top() + board.height() * y);
        let rest = home + drift * depth + vec2(0.0, (1.0 - t) * board.height());
        let id = egui::Id::new(("home-card", i));
        let response = ui.interact(Rect::from_center_size(rest, shape * 0.85), id, Sense::click());
        let near = ui.ctx().animate_bool_with_time(id.with("near"), response.hovered() || response.has_focus(), 0.18);
        let angle = tilt * (1.0 - near) + tilt * (1.0 - t);
        let rect = Rect::from_center_size(rest - vec2(0.0, 14.0 * near), shape * (1.0 + 0.08 * near));
        let turn = |r: Rect, radius: u8, fill: Color32| egui::epaint::RectShape::filled(r, CornerRadius::same(radius), fill);
        // A paper mount, so dark work still reads against the charcoal.
        painter.add(turn(rect.expand(6.0), 18, if near > 0.5 { BUTTER } else { PAPER }).with_angle(angle));
        painter.add(turn(rect, 13, Color32::WHITE).with_texture(card.texture, whole).with_angle_and_pivot(angle, rect.center()));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &card.name));
        focus_ring(ui, &response, rect, 18);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            crate::local_assets::pick(&card.name, &card.file);
        }
    }
}

/// The four studios as large lines of type; the one under the pointer fills with its colour and shows its drawing.
pub(super) fn studios(ui: &mut Ui, width: f32, acts: &mut Vec<Act>) {
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 4.0;
    let size = (width * 0.052).clamp(30.0, 62.0);
    for studio in Studio::ALL {
        let (name, line, fill) = match studio {
            Studio::Vector => (tl!("Vector art"), tl!("Shapes, paths and type"), BUTTER),
            Studio::Pixel => (tl!("Painting"), tl!("Brushes, selections, photos"), GUAVA),
            Studio::Layout => (tl!("Layout"), tl!("Pages, stories and styles"), SKY),
            Studio::Motion => (tl!("Animation"), tl!("Move things over time"), PISTACHIO),
        };
        let (row, response) = ui.allocate_exact_size(vec2(width, size * 1.75), Sense::click());
        let near = ui.ctx().animate_bool_with_time(response.id, response.hovered() || response.has_focus(), 0.22);
        let painter = ui.painter().with_clip_rect(row.intersect(ui.clip_rect()));
        if near > 0.0 {
            let grown = Rect::from_min_size(row.min, vec2(row.height() + (width - row.height()) * near, row.height()));
            painter.rect_filled(grown, CornerRadius::same(28), fill);
        } else {
            painter.hline(row.left() + 20.0..=row.right() - 20.0, row.bottom() - 1.0, Stroke::new(1.0, INK));
        }
        let left = row.left() + 24.0 + 16.0 * near;
        let word = painter.text(pos2(left, row.center().y), egui::Align2::LEFT_CENTER, name, title(size), INK);
        // The line under the word draws itself out from the left.
        if near > 0.0 {
            painter.hline(word.left()..=word.left() + word.width() * near, word.bottom() - size * 0.1, Stroke::new(2.0, INK));
        }
        let art = Rect::from_min_size(pos2(row.right() - 210.0 + 40.0 * (1.0 - near), row.top() + 8.0), vec2(200.0, row.height() - 16.0));
        if near > 0.6 && width > 640.0 {
            painter.rect_filled(art, CornerRadius::same(22), INK);
            studio_art(&painter.with_clip_rect(art.intersect(painter.clip_rect())), art, studio);
        }
        if width > 520.0 {
            let right = if width > 640.0 { row.right() - 234.0 } else { row.right() - 24.0 };
            painter.text(pos2(right, row.center().y), egui::Align2::RIGHT_CENTER, line, FontId::proportional(14.0), INK);
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}. {line}")));
        focus_ring(ui, &response, row, 28);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::New(studio));
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
}

/// The blank sizes standing on a shared baseline, each as large beside the others as it really is.
pub(super) fn blanks(ui: &mut Ui, width: f32, acts: &mut Vec<Act>) {
    let sizes = &crate::templates::SIZES;
    let pixels = |v: f32, millimetres: bool| if millimetres { v * 96.0 / 25.4 } else { v };
    let real: Vec<Vec2> = sizes.iter().map(|s| vec2(pixels(s.width, s.millimetres), pixels(s.height, s.millimetres))).collect();
    let per_row = if width >= 1000.0 { sizes.len() } else { ((width / 130.0) as usize).clamp(2, sizes.len()) };
    let slot = (width - 48.0) / per_row as f32;
    let widest = real.iter().map(|v| v.x).fold(1.0, f32::max);
    let tallest = real.iter().map(|v| v.y).fold(1.0, f32::max);
    // One scale for every shape, so they compare truly.
    let scale = (220.0 / tallest).min((slot - 12.0) / widest.min(1920.0));
    for (row, chunk) in real.chunks(per_row).enumerate() {
        let (band, _) = ui.allocate_exact_size(vec2(width, 230.0), Sense::hover());
        ui.painter().rect_filled(band, CornerRadius::same(36), SKY);
        let base = band.bottom() - 68.0;
        for (i, real) in chunk.iter().enumerate() {
            let index = row * per_row + i;
            let Some(size) = sizes.get(index) else { continue };
            let centre = band.left() + 24.0 + slot * (i as f32 + 0.5);
            let hit = Rect::from_min_max(pos2(centre - slot / 2.0, band.top() + 12.0), pos2(centre + slot / 2.0, band.bottom() - 8.0));
            let response: Response = ui.interact(hit, egui::Id::new(("home-size", index)), Sense::click());
            let near = ui.ctx().animate_bool_with_time(response.id, response.hovered() || response.has_focus(), 0.18);
            let shape = (*real * scale).min(vec2(slot - 8.0, 220.0));
            let page = Rect::from_min_size(pos2(centre - shape.x / 2.0, base - shape.y - 14.0 * near), shape);
            ui.painter().rect_filled(page, CornerRadius::same(10), if near > 0.5 { COSMIC } else { PAPER });
            let name = tl!(size.name);
            let clipped = ui.painter().with_clip_rect(hit.intersect(ui.clip_rect()));
            clipped.text(pos2(centre, base + 20.0), egui::Align2::CENTER_CENTER, name, semibold(13.0), INK);
            clipped.text(pos2(centre, base + 40.0), egui::Align2::CENTER_CENTER, size.size, FontId::proportional(11.0), INK);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}, {}", size.size)));
            focus_ring(ui, &response, hit, 16);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(Act::Blank(index));
            }
        }
    }
}

/// The actions Home opens with, under the logo.
pub(super) fn top_actions(ui: &mut Ui, open: bool, acts: &mut Vec<Act>) {
    if pill(ui, tl!("Open file"), COSMIC, PAPER).clicked() {
        acts.push(Act::Run("file.open"));
    }
    if pill(ui, tl!("Custom size"), PAPER, INK).clicked() {
        acts.push(Act::Run("file.newDialog"));
    }
    if open && pill(ui, tl!("Back to editor"), PAPER, INK).clicked() {
        acts.push(Act::Back);
    }
}
