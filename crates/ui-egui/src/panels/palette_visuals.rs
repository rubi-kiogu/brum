//! The look of plain egui widgets (buttons, sliders, checkboxes, drag values) in panels that use them directly:
//! only the Brum palette, taken from the theme tokens, never egui's default greys and blue.

use craft::ui::runtime::env::Env;
use craft::ui::style::rgba_color;
use egui::{Stroke, Ui, style::WidgetVisuals};

/// Sets the palette on `ui` (and what it lays out): choices are outlined in cosmic with charcoal text, a hovered one sky, a selected
/// or pressed one pistachio with charcoal text; fields are paper with a cosmic edge; text is charcoal.
pub fn apply(ui: &mut Ui) {
    let (cosmic, _on_cosmic, pistachio, on_pistachio, sky, text, paper) = {
        let env = Env::of(ui);
        let t = env.tokens.tokens();
        (
            rgba_color(t.color.accent.fill),
            rgba_color(t.color.text.on_accent_fill),
            rgba_color(t.color.state.selected),
            rgba_color(t.color.text.on_selected),
            rgba_color(t.color.state.hover),
            rgba_color(t.color.text.normal),
            rgba_color(t.color.surface.panel),
        )
    };
    let widget = |bg, fg, edge| WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, edge),
        fg_stroke: Stroke::new(1.0, fg),
        corner_radius: egui::CornerRadius::same(8),
        expansion: 0.0,
    };
    let v = &mut ui.style_mut().visuals;
    v.override_text_color = None;
    v.panel_fill = paper;
    v.window_fill = paper;
    v.extreme_bg_color = paper;
    v.faint_bg_color = sky;
    v.hyperlink_color = cosmic;
    v.widgets.noninteractive = widget(paper, text, sky);
    // Unselected choices have no fill of their own (egui draws their text in this state's ink on the panel), so the
    // ink is charcoal and the edge cosmic.
    v.widgets.inactive = widget(sky, text, cosmic);
    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    v.widgets.hovered = widget(sky, text, cosmic);
    v.widgets.active = widget(pistachio, on_pistachio, pistachio);
    // egui draws keyboard focus with the active look: the charcoal edge tells it from a selected choice.
    v.widgets.active.bg_stroke = Stroke::new(2.0, text);
    v.widgets.open = widget(pistachio, on_pistachio, pistachio);
    v.selection.bg_fill = pistachio;
    v.selection.stroke = Stroke::new(1.0, on_pistachio);
}

/// `ui.add_enabled`, but a control that is off takes a sky fill with no edge and keeps its charcoal text: the toolkit
/// has no look of its own for it and would fade it to grey.
pub fn add_enabled(ui: &mut Ui, on: bool, widget: impl egui::Widget) -> egui::Response {
    if on {
        return ui.add(widget);
    }
    let old = ui.style().clone();
    let sky = rgba_color(Env::of(ui).tokens.tokens().color.state.hover);
    let v = &mut ui.style_mut().visuals;
    v.disabled_alpha = 1.0;
    v.widgets.inactive.weak_bg_fill = sky;
    v.widgets.inactive.bg_fill = sky;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, sky);
    let response = ui.add_enabled(false, widget);
    ui.set_style(old);
    response
}
