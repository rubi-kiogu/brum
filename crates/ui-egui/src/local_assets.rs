//! Templates and elements kept on this machine, outside the program: the web page lists and fetches them, this shows
//! their pictures and opens or places the one that was picked. Nothing here is part of the repository.

use std::sync::{Mutex, MutexGuard};

use egui::{Color32, ColorImage, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};

use crate::BrumApp;

struct Asset {
    template: bool,
    category: String,
    name: String,
    file: String,
    picture: ColorImage,
    texture: Option<TextureHandle>,
    /// The shape of a pale piece in white, drawn in charcoal just behind it so it shows on paper.
    edge: Option<ColorImage>,
    edge_texture: Option<egui::TextureHandle>,
}

#[derive(Default)]
struct Store {
    assets: Vec<Asset>,
    /// Picked and not yet fetched: whether it opens (a template) or is placed, its name and file.
    wanted: Vec<(bool, String, String)>,
    /// Fetched and not yet used.
    arrived: Vec<(bool, String, Vec<u8>)>,
}

static STORE: Mutex<Store> = Mutex::new(Store { assets: Vec::new(), wanted: Vec::new(), arrived: Vec::new() });

fn store() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}


/// Longest side of a card's picture, in pixels.
const PICTURE: u32 = 360;

fn picture(file: &str, bytes: &[u8]) -> Option<ColorImage> {
    if file.ends_with(".svg") {
        use craft_svg::tree::draw::resvg;
        let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default()).ok()?;
        let size = tree.size();
        let scale = PICTURE as f32 / size.width().max(size.height()).max(1.0);
        let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
        let mut pixels = resvg::tiny_skia::Pixmap::new(w, h)?;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
        return Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixels.data()));
    }
    let image = image::load_from_memory(bytes).ok()?.thumbnail(PICTURE, PICTURE).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw()))
}

/// Whether what shows of the picture is nearly all light, as white and pale yellow pieces are.
fn pale(picture: &ColorImage) -> bool {
    let (mut seen, mut light) = (0usize, 0usize);
    for p in picture.pixels.iter().filter(|p| p.a() > 32) {
        let [r, g, b, a] = p.to_srgba_unmultiplied();
        seen += 1;
        light += usize::from(a > 32 && 0.21 * f32::from(r) + 0.72 * f32::from(g) + 0.07 * f32::from(b) > 215.0);
    }
    seen > 0 && light * 10 > seen * 8
}

fn silhouette(picture: &ColorImage) -> ColorImage {
    let mut out = picture.clone();
    for p in &mut out.pixels {
        *p = egui::Color32::from_white_alpha(p.a());
    }
    out
}

/// List one asset. `thumb` is the file name of `bytes`, its small picture.
pub fn add(template: bool, category: &str, name: &str, file: &str, thumb: &str, bytes: &[u8]) {
    let Some(picture) = picture(thumb, bytes) else { return };
    let mut store = store();
    let edge = pale(&picture).then(|| silhouette(&picture));
    store.assets.push(Asset { edge, edge_texture: None, template, category: category.into(), name: name.into(), file: file.into(), picture, texture: None });
    // Pictures arrive in any order.
    store.assets.sort_by(|a, b| a.name.cmp(&b.name));
}

/// The files picked since the last call, for the page to fetch.
pub fn take_wanted() -> Vec<(bool, String, String)> {
    std::mem::take(&mut store().wanted)
}

/// The bytes of a picked file.
pub fn arrived(template: bool, name: String, bytes: Vec<u8>) {
    store().arrived.push((template, name, bytes));
}

/// Open the templates and place the elements that have arrived.
pub(crate) fn deliver(app: &mut BrumApp) {
    let arrived = std::mem::take(&mut store().arrived);
    for (template, name, bytes) in arrived {
        if template || app.session.active().is_none() {
            crate::io::open_bytes_reporting(app, &name, &bytes);
        } else if let Err(e) = place_element(app, &name, &bytes) {
            app.status(e);
        }
    }
}

/// Places an element at its own size, or scaled to sit inside the page when it is larger than that.
fn place_element(app: &mut BrumApp, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut params = serde_json::json!({ "name": name, "dataBase64": brum_format::base64_encode(bytes) });
    let info = app.session.execute("file.place.info", &params).map_err(|e| e.to_string())?;
    let page = app.session.active().and_then(|s| s.doc.artboards.first()).map(|a| a.rect);
    if let (Some(page), Some(w), Some(h)) = (page, info["width"].as_f64(), info["height"].as_f64()) {
        let (most_w, most_h) = (page.width() * 0.6, page.height() * 0.6);
        if w > most_w || h > most_h {
            let c = page.center();
            params["rect"] = serde_json::json!([c.x - most_w / 2.0, c.y - most_h / 2.0, most_w, most_h]);
        }
    }
    crate::place::run_for_user(app, &params).map(|_| ())
}

/// A template's picture, ready to draw.
pub(crate) struct Card {
    pub texture: egui::TextureId,
    /// Width over height.
    pub aspect: f32,
    pub name: String,
    pub file: String,
}

/// Up to `count` templates, spread across the set.
pub(crate) fn cards(ctx: &egui::Context, count: usize) -> Vec<Card> {
    let mut store = store();
    let total = store.assets.iter().filter(|a| a.template).count();
    let step = (total / count.max(1)).max(1);
    store
        .assets
        .iter_mut()
        .filter(|a| a.template)
        .step_by(step)
        .take(count)
        .map(|a| {
            let texture = a.texture.get_or_insert_with(|| ctx.load_texture(&a.file, a.picture.clone(), TextureOptions::LINEAR));
            let size = texture.size_vec2();
            Card { texture: texture.id(), aspect: size.x / size.y.max(1.0), name: a.name.clone(), file: a.file.clone() }
        })
        .collect()
}

/// Ask for the template `name` to be fetched and opened.
pub(crate) fn pick(name: &str, file: &str) {
    let extension = file.rsplit('.').next().unwrap_or_default();
    store().wanted.push((true, format!("{name}.{extension}"), file.into()));
}

/// The categories of the kept templates, or elements, in order.
pub(crate) fn categories(template: bool) -> Vec<String> {
    let mut found: Vec<String> = store().assets.iter().filter(|a| a.template == template).map(|a| a.category.clone()).collect();
    found.sort();
    found.dedup();
    found
}

pub(crate) fn has(template: bool) -> bool {
    store().assets.iter().any(|a| a.template == template)
}

/// Cards `side` wide for every template, or every element, `per_row` across. True when one was picked.
pub(crate) fn grid(ui: &mut Ui, template: bool, category: Option<&str>, per_row: usize, side: f32, limit: Option<usize>) -> bool {
    let mut store = store();
    let Store { assets, wanted, .. } = &mut *store;
    let mut picked = false;
    let shown: Vec<&mut Asset> = assets.iter_mut().filter(|a| a.template == template && category.is_none_or(|c| a.category == c)).collect();
    let tall = if template { side * 1.4 } else { side };
    // A limited list samples evenly, so it shows the variety rather than the first folder.
    let step = limit.map_or(1, |n| (shown.len() / n.max(1)).max(1));
    let mut shown = shown.into_iter().step_by(step).take(limit.unwrap_or(usize::MAX)).peekable();
    while shown.peek().is_some() {
        ui.horizontal(|ui| {
            for asset in shown.by_ref().take(per_row) {
                let (card, response) = ui.allocate_exact_size(vec2(side, tall), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &asset.name));
                if !ui.is_rect_visible(card) {
                    continue;
                }
                // No tile behind it: the piece itself grows under the pointer.
                let near = ui.ctx().animate_bool_with_time(response.id, response.hovered() || response.has_focus(), 0.18);
                let texture = asset.texture.get_or_insert_with(|| ui.ctx().load_texture(&asset.file, asset.picture.clone(), TextureOptions::LINEAR));
                let size = texture.size_vec2();
                let room = card.shrink(10.0 - 8.0 * near).size();
                let fit = Rect::from_center_size(card.center(), size * (room.x / size.x).min(room.y / size.y));
                if let Some(edge) = &asset.edge {
                    let edge = asset.edge_texture.get_or_insert_with(|| ui.ctx().load_texture(format!("{}-edge", asset.file), edge.clone(), TextureOptions::LINEAR));
                    let ink = crate::blocks::INK;
                    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    for by in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                        ui.painter().image(edge.id(), fit.translate(by), whole, ink);
                    }
                }
                ui.painter().image(texture.id(), fit, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                if response.on_hover_text(&asset.name).clicked() {
                    let extension = asset.file.rsplit('.').next().unwrap_or_default();
                    wanted.push((template, format!("{}.{extension}", asset.name), asset.file.clone()));
                    picked = true;
                }
            }
        });
    }
    picked
}
