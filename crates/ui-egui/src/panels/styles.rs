//! The Layout studio's Styles panel (Window › Styles): paragraph and character styles side by side. Create from
//! the selected text, apply to the selected frames (or their whole story), change a few attributes, and base one
//! style on another. Every button runs a `paraStyle.*`, `charStyle.*` or `layout.style.setBase` command.

use egui::{Button, ComboBox, DragValue, Ui};
use serde_json::{Value, json};

use craft::ui::contract::{Politeness, announce};

use crate::BrumApp;

pub const ID: &str = "styles";

const BLOOM: egui::Color32 = egui::Color32::from_rgb(0xe9, 0x6d, 0x7f);

#[derive(Clone, Debug)]
pub struct StylesUi {
    /// Paragraph styles when true, character styles when false.
    pub para: bool,
    pub selected: String,
    pub new_name: String,
    /// The selected style's attributes, as the fields edit them.
    pub attrs: serde_json::Map<String, Value>,
    /// What the attribute fields were read for.
    pub read_for: Option<(u64, u64, bool, String)>,
    pub notice: String,
}

impl Default for StylesUi {
    fn default() -> Self {
        StylesUi { para: true, selected: String::new(), new_name: String::new(), attrs: Default::default(), read_for: None, notice: String::new() }
    }
}

const JUSTIFY: [(&str, &str); 8] = [
    ("Left", "Align left"),
    ("Center", "Align center"),
    ("Right", "Align right"),
    ("JustifyLeft", "Justify, last line left"),
    ("JustifyCenter", "Justify, last line centre"),
    ("JustifyRight", "Justify, last line right"),
    ("JustifyAll", "Justify all lines"),
    ("Auto", "Align to the start of the text direction"),
];

fn say(app: &mut BrumApp, ctx: &egui::Context, r: Result<Value, String>, done: &str) -> bool {
    let ok = r.is_ok();
    app.ui.styles.notice = match r {
        Ok(_) => done.to_string(),
        Err(e) => e,
    };
    announce(ctx, &app.ui.styles.notice.clone(), if ok { Politeness::Polite } else { Politeness::Assertive });
    ok
}

pub fn show(app: &mut BrumApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else {
        super::empty_state(ui, "type", tl!("No document"), tl!("Open a document to work with styles."));
        return;
    };
    let key = (st.uid, st.revision);
    let selected_frames: Vec<u64> = st.selection.objects.iter().map(|n| n.0).collect();
    super::palette_visuals::apply(ui);
    let ctx = ui.ctx().clone();
    let kind = if app.ui.styles.para { "paraStyle" } else { "charStyle" };
    let basekind = if app.ui.styles.para { "para" } else { "char" };
    let list = app.run(&format!("{kind}.list"), json!({})).unwrap_or(Value::Null);
    let styles: Vec<Value> = list.get("styles").and_then(Value::as_array).cloned().unwrap_or_default();
    let names: Vec<String> = styles.iter().filter_map(|s| s.get("name").and_then(Value::as_str).map(str::to_string)).collect();
    if !names.contains(&app.ui.styles.selected) {
        app.ui.styles.selected = names.first().cloned().unwrap_or_default();
    }
    let sel = app.ui.styles.selected.clone();
    let cur = styles.iter().find(|s| s.get("name").and_then(Value::as_str) == Some(&sel)).cloned().unwrap_or(Value::Null);
    let attrs = cur.get("attrs").cloned().unwrap_or(Value::Null);
    let read_key = (key.0, key.1, app.ui.styles.para, sel.clone());
    if app.ui.styles.read_for.as_ref() != Some(&read_key) {
        let st = &mut app.ui.styles;
        st.attrs = attrs.as_object().cloned().unwrap_or_default();
        st.read_for = Some(read_key);
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.strong(tl!("Styles"));
        ui.horizontal(|ui| {
            if ui.selectable_label(app.ui.styles.para, tl!("Paragraph")).clicked() {
                app.ui.styles.para = true;
            }
            if ui.selectable_label(!app.ui.styles.para, tl!("Character")).clicked() {
                app.ui.styles.para = false;
            }
        });
        for s in &styles {
            let n = s.get("name").and_then(Value::as_str).unwrap_or("");
            let uses = s.get("uses").and_then(Value::as_u64).unwrap_or(0);
            let based = s.get("basedOn").and_then(Value::as_str).map(|b| format!(", {} {b}", tl!("based on"))).unwrap_or_default();
            if ui.selectable_label(n == sel, format!("{n}  ({uses}{based})")).clicked() {
                app.ui.styles.selected = n.to_string();
            }
        }
        ui.horizontal_wrapped(|ui| {
            let ids: Vec<Value> = selected_frames.iter().map(|i| json!(i)).collect();
            if crate::panels::palette_visuals::add_enabled(ui, !ids.is_empty(), Button::new(tl!("Apply to selection"))).on_hover_text(tl!("Applies to the selected text frames")).clicked() {
                let r = app.run(&format!("{kind}.apply"), json!({ "name": sel, "ids": ids }));
                say(app, &ctx, r, tl!("Applied the style."));
            }
            if crate::panels::palette_visuals::add_enabled(ui, !ids.is_empty(), Button::new(tl!("Apply and clear overrides"))).clicked() {
                let r = app.run(&format!("{kind}.apply"), json!({ "name": sel, "ids": ids, "clearOverrides": true }));
                say(app, &ctx, r, tl!("Applied the style and cleared overrides."));
            }
        });
        ui.separator();
        ui.strong(tl!("Style options"));
        let mut changed = false;
        {
            let para = app.ui.styles.para;
            let m = &mut app.ui.styles.attrs;
            let mut num = |ui: &mut Ui, m: &mut serde_json::Map<String, Value>, key: &str, label: &str, def: f64, lo: f64, hi: f64| -> bool {
                let mut c = false;
                let mut v = m.get(key).and_then(Value::as_f64).unwrap_or(def);
                ui.horizontal(|ui| {
                    let l = ui.label(label);
                    let r = ui.add(DragValue::new(&mut v).range(lo..=hi).speed(0.25)).labelled_by(l.id);
                    if r.changed() && (!r.dragged() || r.drag_stopped()) {
                        m.insert(key.to_string(), json!(v));
                        c = true;
                    }
                });
                c
            };
            let mut text = |ui: &mut Ui, m: &mut serde_json::Map<String, Value>, key: &str, label: &str| -> bool {
                let mut c = false;
                let mut v = m.get(key).and_then(Value::as_str).unwrap_or("").to_string();
                ui.horizontal(|ui| {
                    let l = ui.label(label);
                    let r = ui.text_edit_singleline(&mut v).labelled_by(l.id);
                    if r.lost_focus() && m.get(key).and_then(Value::as_str) != Some(v.as_str()) && !v.trim().is_empty() {
                        m.insert(key.to_string(), json!(v.trim()));
                        c = true;
                    }
                });
                c
            };
            if para {
                let cur = m.get("justify").and_then(Value::as_str).unwrap_or("Left").to_string();
                let shown = JUSTIFY.iter().find(|j| j.0 == cur).map_or(cur.as_str(), |j| j.1).to_string();
                ComboBox::from_label(tl!("Alignment")).selected_text(tl!(&shown)).show_ui(ui, |ui| {
                    for (id, label) in JUSTIFY {
                        if ui.selectable_label(cur == id, tl!(label)).clicked() {
                            m.insert("justify".to_string(), json!(id));
                            changed = true;
                        }
                    }
                });
                changed |= num(ui, m, "left_indent", tl!("Left indent"), 0.0, -1296.0, 1296.0);
                changed |= num(ui, m, "right_indent", tl!("Right indent"), 0.0, -1296.0, 1296.0);
                changed |= num(ui, m, "first_line_indent", tl!("First line indent"), 0.0, -1296.0, 1296.0);
                changed |= num(ui, m, "space_before", tl!("Space before"), 0.0, -1296.0, 1296.0);
                changed |= num(ui, m, "space_after", tl!("Space after"), 0.0, -1296.0, 1296.0);
                let mut h = m.get("hyphenate").and_then(Value::as_bool).unwrap_or(false);
                if ui.checkbox(&mut h, tl!("Hyphenate")).changed() {
                    m.insert("hyphenate".to_string(), json!(h));
                    changed = true;
                }
                ui.label(tl!("Keep options and widow and orphan control are not in the engine yet."));
            } else {
                changed |= text(ui, m, "font_family", tl!("Font family"));
                changed |= text(ui, m, "font_style", tl!("Font style"));
                changed |= num(ui, m, "size", tl!("Size"), 12.0, 0.1, 1296.0);
                let auto = m.get("leading").is_none_or(Value::is_null);
                let mut a = auto;
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut a, tl!("Automatic leading")).changed() {
                        let size = m.get("size").and_then(Value::as_f64).unwrap_or(12.0);
                        m.insert("leading".to_string(), if a { Value::Null } else { json!(size * 1.2) });
                        changed = true;
                    }
                });
                if !auto {
                    changed |= num(ui, m, "leading", tl!("Leading"), 14.0, 0.1, 5000.0);
                }
                changed |= num(ui, m, "tracking", tl!("Tracking"), 0.0, -1000.0, 10000.0);
                let rgb = m.get("fill").and_then(|f| f.get("color")).map(|c| {
                    let g = |k: &str| (c.get(k).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
                    [g("r"), g("g"), g("b")]
                });
                let mut rgb = rgb.unwrap_or([0, 0, 0]);
                ui.horizontal(|ui| {
                    let l = ui.label(tl!("Colour"));
                    if ui.color_edit_button_srgb(&mut rgb).labelled_by(l.id).changed() {
                        m.insert("fill".to_string(), json!({ "type": "solid", "color": { "model": "rgb", "r": f64::from(rgb[0]) / 255.0, "g": f64::from(rgb[1]) / 255.0, "b": f64::from(rgb[2]) / 255.0 } }));
                        changed = true;
                    }
                });
            }
        }
        if changed {
            let merged = app.ui.styles.attrs.clone();
            let r = app.run(&format!("{kind}.setAttrs"), json!({ "name": sel, "attrs": merged }));
            app.ui.styles.read_for = None;
            say(app, &ctx, r, tl!("Changed the style."));
        }
        // Based on.
        let current_base = cur.get("basedOn").and_then(Value::as_str).map(str::to_string);
        ComboBox::from_label(tl!("Based on")).selected_text(current_base.clone().unwrap_or_else(|| tl!("None").to_string())).show_ui(ui, |ui| {
            if ui.selectable_label(current_base.is_none(), tl!("None")).clicked() {
                let r = app.run("layout.style.setBase", json!({ "kind": basekind, "name": sel, "base": null }));
                say(app, &ctx, r, tl!("Took the base off."));
            }
            for n in names.iter().filter(|n| **n != sel) {
                if ui.selectable_label(current_base.as_deref() == Some(n.as_str()), n).clicked() {
                    let r = app.run("layout.style.setBase", json!({ "kind": basekind, "name": sel, "base": n }));
                    say(app, &ctx, r, tl!("Based the style on another."));
                }
            }
        });
        ui.label(tl!("A style based on another takes its attributes first, then its own. Apply it again after changing the base."));
        ui.separator();
        ui.text_edit_singleline(&mut app.ui.styles.new_name).labelled_by(ui.label(tl!("New style name")).id);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tl!("New from selected text")).clicked() {
                let n = app.ui.styles.new_name.trim().to_string();
                let params = if n.is_empty() { json!({}) } else { json!({ "name": n }) };
                let r = app.run(&format!("{kind}.new"), params);
                say(app, &ctx, r, tl!("Made a style."));
            }
            if crate::panels::palette_visuals::add_enabled(ui, sel != names.first().cloned().unwrap_or_default(), Button::new(tl!("Delete style"))).clicked() {
                let r = app.run(&format!("{kind}.delete"), json!({ "name": sel }));
                say(app, &ctx, r, tl!("Deleted the style."));
            }
            if ui.button(tl!("Duplicate")).clicked() {
                let r = app.run(&format!("{kind}.duplicate"), json!({ "name": sel }));
                say(app, &ctx, r, tl!("Duplicated the style."));
            }
        });
        if !app.ui.styles.notice.is_empty() {
            ui.separator();
            let n = app.ui.styles.notice.clone();
            if n.contains("must") || n.contains("give") || n.contains("already") || n.contains("no ") {
                ui.colored_label(BLOOM, n);
            } else {
                ui.label(n);
            }
        }
    });
}
