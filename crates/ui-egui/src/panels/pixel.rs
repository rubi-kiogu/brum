//! The Pixel studio's panel (Window › Pixel): New Pixel Layer, Make Pixel Layer, the pixel selection, live
//! adjustments (Brightness/Contrast, Hue/Saturation, Levels, Invert; they are effects) and layer masks. Every button
//! runs a command. The tool options (size, hardness, opacity, fill tolerance) sit in the Control bar.

use egui::{Button, DragValue, Slider, Ui};
use serde_json::{Value, json};

use craft::ui::contract::{Politeness, announce};

use crate::BrumApp;

pub const ID: &str = "pixel";

/// What the panel keeps while the window is open; none of it is part of the document.
#[derive(Clone, Debug)]
pub struct PixelUi {
    pub brightness: f64,
    pub contrast: f64,
    pub hue: f64,
    pub saturation: f64,
    pub lightness: f64,
    pub black: f64,
    pub white: f64,
    pub gamma: f64,
    /// The last thing a button did, in plain words (also what it could not do).
    pub notice: String,
}

impl Default for PixelUi {
    fn default() -> Self {
        PixelUi { brightness: 0.0, contrast: 0.0, hue: 0.0, saturation: 0.0, lightness: 0.0, black: 0.0, white: 255.0, gamma: 1.0, notice: String::new() }
    }
}

fn say(app: &mut BrumApp, ctx: &egui::Context, r: Result<Value, String>, done: &str) {
    app.ui.pixel.notice = match r {
        Ok(v) => match v.get("warning").and_then(Value::as_str) {
            Some(w) => format!("{done} {w}"),
            None => done.to_string(),
        },
        Err(e) => e,
    };
    announce(ctx, &app.ui.pixel.notice.clone(), Politeness::Polite);
}

fn number(ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        let decimals = if range.end() - range.start() > 10.0 { 0 } else { 2 };
        ui.add(Slider::new(v, range).max_decimals(decimals)).labelled_by(l.id);
    });
}

pub fn show(app: &mut BrumApp, ui: &mut Ui) {
    if app.session.active().is_none() {
        super::empty_state(ui, "sparkles", tl!("No document"), tl!("Open a document to paint on it."));
        return;
    }
    super::palette_visuals::apply(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(tl!("Pixel layers sit in the same Layers panel as vector art. Paint with the Pixel tools; Place an image, then make it a pixel layer to paint on it."));
        ui.horizontal_wrapped(|ui| {
            if ui.add(Button::new(tl!("New pixel layer"))).clicked() {
                let r = app.run("pixel.newLayer", json!({}));
                say(app, ui.ctx(), r, tl!("Made a pixel layer."));
            }
            if ui.add(Button::new(tl!("Make pixel layer"))).on_hover_text(tl!("Turns the selected placed image into a pixel layer")).clicked() {
                let r = app.run("pixel.rasterize", json!({}));
                say(app, ui.ctx(), r, tl!("Made a pixel layer."));
            }
            if ui.add(Button::new(tl!("Clear selection"))).clicked() {
                let r = app.run("pixel.select", json!({ "shape": "clear" }));
                say(app, ui.ctx(), r, tl!("Selection cleared."));
            }
        });
        ui.separator();
        adjustments(app, ui);
        ui.separator();
        masks(app, ui);
        if !app.ui.pixel.notice.is_empty() {
            ui.separator();
            ui.label(app.ui.pixel.notice.clone());
        }
    });
}

/// The effect each adjustment is, with its name.
const KINDS: [(&str, &str); 4] =
    [("adjust.brightnessContrast", "Brightness/Contrast"), ("adjust.hueSaturation", "Hue/Saturation"), ("adjust.levels", "Levels"), ("addon.color.invert", "Invert")];

/// Live adjustments on the selected object: added from the sliders, then shown, hidden, changed or removed. The
/// pixels themselves stay as they are.
fn adjustments(app: &mut BrumApp, ui: &mut Ui) {
    let found = app.session.active().and_then(|st| {
        let id = *st.selection.objects.first()?;
        let effects: Vec<(usize, &'static str, bool)> = st
            .doc
            .node(id)?
            .appearance
            .effects
            .iter()
            .enumerate()
            .filter_map(|(i, e)| KINDS.iter().find(|(kind, _)| *kind == e.id).map(|(_, name)| (i, *name, e.visible)))
            .collect();
        Some((id.0, effects))
    });
    ui.label(tl!("Adjustments stay editable: the pixels under them are not changed. They cover the whole selected layer."));
    let Some((id, effects)) = found else {
        ui.label(tl!("Select a layer to adjust it."));
        return;
    };
    let mut run: Option<(&str, Value, &str)> = None;
    for (index, name, visible) in effects {
        ui.horizontal_wrapped(|ui| {
            let mut on = visible;
            if ui.checkbox(&mut on, crate::i18n::t(name)).changed() {
                run = Some(("effect.setParams", json!({ "ids": [id], "item": null, "index": index, "visible": on }), "Changed the adjustment."));
            }
            if ui.button(tl!("Update")).on_hover_text(tl!("Gives it the values of the sliders below")).clicked() {
                if let Some(params) = app.session.active().and_then(|st| st.doc.node(brum_doc::NodeId(id))).and_then(|n| n.appearance.effects.get(index)).map(|e| sliders(&app.ui.pixel, &e.id)) {
                    run = Some(("effect.setParams", json!({ "ids": [id], "item": null, "index": index, "params": params }), "Changed the adjustment."));
                }
            }
            if ui.button(tl!("Remove")).clicked() {
                run = Some(("effect.remove", json!({ "ids": [id], "item": null, "index": index }), "Removed the adjustment."));
            }
        });
    }
    let mut add = None;
    {
        let p = &mut app.ui.pixel;
        ui.strong(tl!("Brightness/Contrast"));
        number(ui, tl!("Brightness"), &mut p.brightness, -100.0..=100.0);
        number(ui, tl!("Contrast"), &mut p.contrast, -100.0..=100.0);
        if ui.button(tl!("Add brightness and contrast")).clicked() {
            add = Some(KINDS[0].0);
        }
        ui.strong(tl!("Hue/Saturation"));
        number(ui, tl!("Hue"), &mut p.hue, -180.0..=180.0);
        number(ui, tl!("Saturation"), &mut p.saturation, -100.0..=100.0);
        number(ui, tl!("Lightness"), &mut p.lightness, -100.0..=100.0);
        if ui.button(tl!("Add hue and saturation")).clicked() {
            add = Some(KINDS[1].0);
        }
        ui.strong(tl!("Levels"));
        number(ui, tl!("Black point"), &mut p.black, 0.0..=254.0);
        number(ui, tl!("White point"), &mut p.white, 1.0..=255.0);
        number(ui, tl!("Gamma"), &mut p.gamma, 0.1..=10.0);
        if ui.button(tl!("Add levels")).clicked() {
            add = Some(KINDS[2].0);
        }
        if ui.button(tl!("Add invert")).clicked() {
            add = Some(KINDS[3].0);
        }
        if let Some(kind) = add {
            run = Some(("effect.apply", json!({ "effect": kind, "params": sliders(p, kind), "ids": [id], "item": null }), "Added the adjustment."));
        }
    }
    if let Some((command, params, done)) = run {
        let r = app.run(command, params);
        say(app, ui.ctx(), r, crate::i18n::t(done));
    }
}

/// What the sliders say for the effect `kind`.
fn sliders(p: &PixelUi, kind: &str) -> Value {
    match kind {
        "adjust.brightnessContrast" => json!({ "brightness": p.brightness, "contrast": p.contrast }),
        "adjust.hueSaturation" => json!({ "hue": p.hue, "saturation": p.saturation, "lightness": p.lightness }),
        "adjust.levels" => json!({ "inputBlack": p.black, "inputWhite": p.white, "gamma": p.gamma }),
        _ => json!({}),
    }
}

fn masks(app: &mut BrumApp, ui: &mut Ui) {
    let (selected, masked, area) = app.session.active().map_or((false, false, false), |st| {
        let node = st.selection.objects.first().and_then(|id| st.doc.node(*id));
        (node.is_some(), node.is_some_and(|n| n.extras().mask.is_some()), st.doc.pixel_selection.is_some())
    });
    ui.label(tl!("A mask hides part of the selected layer and keeps its pixels. Select an area first."));
    let mut run: Option<(&str, Value, &str)> = None;
    ui.horizontal_wrapped(|ui| {
        use crate::panels::palette_visuals::add_enabled;
        if add_enabled(ui, selected && area, Button::new(tl!("Mask to selection"))).clicked() {
            run = Some(("pixel.mask", json!({}), "Added the mask."));
        }
        if add_enabled(ui, selected && area, Button::new(tl!("Hide selection"))).clicked() {
            run = Some(("pixel.mask", json!({ "invert": true }), "Added the mask."));
        }
        if add_enabled(ui, masked, Button::new(tl!("Remove mask"))).clicked() {
            run = Some(("pixel.removeMask", json!({}), "Removed the mask."));
        }
    });
    if let Some((command, params, done)) = run {
        let r = app.run(command, params);
        say(app, ui.ctx(), r, crate::i18n::t(done));
    }
}

/// The Control bar's options while a Pixel tool is chosen: size, hardness and opacity for the brush and
/// eraser; opacity and tolerance for the fill. Returns whether a Pixel tool is chosen.
pub fn control_bar(app: &mut BrumApp, ui: &mut Ui) -> bool {
    let tool = app.session.tool_id();
    if !brum_tools::pixel::IDS.contains(&tool) {
        return false;
    }
    super::palette_visuals::apply(ui);
    let o = app.session.tool_options();
    let get = |k: &str, d: f64| o.get(k).and_then(Value::as_f64).unwrap_or(d);
    let paints = tool == brum_tools::pixel::BRUSH || tool == brum_tools::pixel::ERASER;
    let mut set: Vec<(&str, f64)> = Vec::new();
    let rgb = brum_engine::cmd::pixel::brush_color(&app.session);
    ui.horizontal(|ui| {
        if tool != brum_tools::pixel::RECT && tool != brum_tools::pixel::ELLIPSE {
            // The colour the tool paints with: the Fill or Stroke of the Color panel, whichever is in front.
            ui.label(tl!("Colour"));
            let (rect, chip) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 4.0, egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, ui.visuals().text_color()), egui::StrokeKind::Inside);
            chip.on_hover_text(tl!("The colour is the one in front in the Color panel (Fill or Stroke)"));
            // The colour in words too, so it is not told by the chip alone.
            ui.label(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
        }
        let mut field = |ui: &mut Ui, label: &str, key: &'static str, v: f64, range: std::ops::RangeInclusive<f64>, scale: f64, suffix: &str| {
            let l = ui.label(label);
            let mut shown = v * scale;
            if ui.add(DragValue::new(&mut shown).range(range).suffix(suffix).speed(0.5)).labelled_by(l.id).changed() {
                set.push((key, shown / scale));
            }
        };
        if paints {
            field(ui, tl!("Size"), "size", get("size", 24.0), 1.0..=2000.0, 1.0, " px");
            field(ui, tl!("Hardness"), "hardness", get("hardness", 0.8), 0.0..=100.0, 100.0, " %");
            field(ui, tl!("Opacity"), "opacity", get("opacity", 1.0), 0.0..=100.0, 100.0, " %");
        } else if tool == brum_tools::pixel::FILL {
            field(ui, tl!("Opacity"), "opacity", get("opacity", 1.0), 0.0..=100.0, 100.0, " %");
            field(ui, tl!("Tolerance"), "tolerance", get("tolerance", 32.0), 0.0..=255.0, 1.0, "");
        } else {
            ui.label(tl!("Drag to select. A click clears the selection."));
        }
    });
    for (key, value) in set {
        app.run("tool.setOption", json!({ "key": key, "value": value })).ok();
    }
    true
}

/// The selected pixel layer's size in pixels, when the one selected object is a pixel layer.
pub fn selected_layer(app: &BrumApp) -> Option<(u32, u32)> {
    let st = app.session.active()?;
    let [one] = st.selection.objects[..] else { return None };
    match &st.doc.node(one)?.kind {
        brum_doc::NodeKind::Image(im) if brum_engine::cmd::pixel::is_pixel_key(&im.key) => Some((im.width, im.height)),
        _ => None,
    }
}

/// The Control bar for a selected pixel layer, in place of the image items (Unembed, Image Trace, Crop Image,
/// which do not apply to pixels the Pixel studio paints): its size and the pixel selection.
pub fn layer_controls(app: &mut BrumApp, ui: &mut Ui) {
    let Some((w, h)) = selected_layer(app) else { return };
    super::palette_visuals::apply(ui);
    let has_selection = app.session.active().is_some_and(|st| st.doc.pixel_selection.is_some());
    ui.horizontal(|ui| {
        ui.label(format!("{w} × {h} px"));
        if ui.add(Button::new(tl!("Select all"))).on_hover_text(tl!("Selects the whole pixel layer")).clicked() {
            if let Some(a) = app.session.active().and_then(|st| st.selection.objects.first().and_then(|id| st.doc.node(*id))).and_then(|n| match &n.kind {
                brum_doc::NodeKind::Image(im) => {
                    let corners = [(0.0, 0.0), (f64::from(im.width), 0.0), (0.0, f64::from(im.height)), (f64::from(im.width), f64::from(im.height))].map(|c| im.xf * craft_geom::Point::new(c.0, c.1));
                    let (x0, x1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
                    let (y0, y1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
                    Some(craft_geom::Rect::new(x0, y0, x1, y1))
                }
                _ => None,
            }) {
                let r = app.run("pixel.select", json!({ "shape": "rect", "x": a.x0, "y": a.y0, "width": a.width(), "height": a.height() }));
                say(app, ui.ctx(), r, tl!("Selected the whole layer."));
            }
        }
        if crate::panels::palette_visuals::add_enabled(ui, has_selection, Button::new(tl!("Clear selection"))).clicked() {
            let r = app.run("pixel.select", json!({ "shape": "clear" }));
            say(app, ui.ctx(), r, tl!("Selection cleared."));
        }
    });
}
