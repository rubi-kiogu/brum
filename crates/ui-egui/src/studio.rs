//! Studios: Vector, Pixel, Layout and Motion. One document and one set of layers stay open; the studio
//! picks which tools the rail shows and which panels are open. Vector is the whole app. Pixel and
//! Layout list only what works today (their own tools arrive in later stages) and say so.
//! `app.studio` switches it; the choice is saved in the preferences (`ui.studio`).

use craft::behavior::dock::Action;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::BrumApp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Studio {
    #[default]
    Vector,
    Pixel,
    Layout,
    Motion,
}

impl Studio {
    pub const ALL: [Studio; 4] = [Studio::Vector, Studio::Pixel, Studio::Layout, Studio::Motion];

    pub fn id(self) -> &'static str {
        match self {
            Studio::Vector => "vector",
            Studio::Pixel => "pixel",
            Studio::Layout => "layout",
            Studio::Motion => "motion",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Studio::Vector => "Vector",
            Studio::Pixel => "Pixel",
            Studio::Layout => "Layout",
            Studio::Motion => "Motion",
        }
    }

    pub fn from_id(id: &str) -> Option<Studio> {
        Studio::ALL.into_iter().find(|s| s.id().eq_ignore_ascii_case(id.trim()))
    }

    /// The tools this studio shows; `None` is every tool.
    pub fn tools(self) -> Option<&'static [&'static str]> {
        match self {
            Studio::Vector => None,
            Studio::Pixel => Some(&["selection", "pixelBrush", "pixelEraser", "pixelFill", "pixelRect", "pixelEllipse", "eyedropper", "hand", "zoom"]),
            Studio::Layout => Some(&["selection", "directSelection", "rectangle", "areaType", "type", "hand", "zoom"]),
            Studio::Motion => Some(&["selection", "directSelection", "hand", "zoom"]),
        }
    }

    /// The panels this studio keeps open; `None` is the panels as the user set them.
    pub fn panels(self) -> Option<&'static [&'static str]> {
        match self {
            Studio::Vector => None,
            Studio::Pixel => Some(&["layers", "pixel", "color", "swatches", "navigator", "history"]),
            Studio::Layout => Some(&["layers", "pages", "styles", "color", "swatches", "character", "paragraph", "navigator", "history"]),
            Studio::Motion => Some(&["layers", "motion", "timeline", "navigator", "history"]),
        }
    }

    /// What is not working yet, shown beside the switch; `None` for Vector.
    pub fn note(self) -> Option<&'static str> {
        match self {
            Studio::Vector => None,
            Studio::Pixel => Some("Partly built: no masks, filters or live adjustments"),
            Studio::Layout => Some("Partly built: facing pages, no tables, no footnotes, no print output"),
            Studio::Motion => Some("Partly built: no sound"),
        }
    }
}

impl Studio {
    /// Control bar groups this studio leaves out (they act on what the studio cannot yet do).
    pub fn hides_control_group(self, group: &str) -> bool {
        match self {
            Studio::Vector => false,
            Studio::Pixel | Studio::Motion => ["anchors", "graphicStyle", "character", "paragraph", "verticalAlignment", "artboardOptions"].contains(&group),
            Studio::Layout => ["anchors", "graphicStyle"].contains(&group),
        }
    }
}

/// Whether the rail keeps tool `id` in the current studio.
pub(crate) fn keeps_tool(studio: Studio, id: &str) -> bool {
    // The pixel tools work in the Pixel studio only.
    if id.starts_with("pixel") {
        return studio == Studio::Pixel;
    }
    studio.tools().is_none_or(|tools| tools.contains(&id))
}

fn is_chrome(id: &str) -> bool {
    id == crate::panel_docking::CANVAS || id == crate::toolbar::TOOLS || id.starts_with("toolbar:") || id.starts_with("strip:")
}

/// Why a `tool:<id>` command is off in the current studio, or `None`.
pub(crate) fn tool_off(app: &BrumApp, command: &str) -> Option<String> {
    let id = command.strip_prefix("tool:")?;
    let studio = app.ui.studio;
    (!keeps_tool(studio, id)).then(|| if id.starts_with("pixel") { "Works in the Pixel studio only".to_string() } else { format!("Not available in the {} studio yet", studio.label()) })
}

/// Switches studio. The document, its layers, selection, undo history and zoom live in the session
/// and are not touched. The panels return to the Vector arrangement exactly as it was (a copy kept
/// when Vector was left), then the panels this studio does not use close.
pub fn switch(app: &mut BrumApp, studio: Studio) -> Result<Value, String> {
    if app.ui.studio != studio {
        if app.ui.studio == Studio::Vector {
            app.ui.studio_dock = Some(app.ui.dock_workspace.clone());
        }
        if let Some(saved) = app.ui.studio_dock.clone() {
            app.ui.dock_workspace = saved;
            crate::panel_docking::settle(app);
        }
        if studio == Studio::Vector {
            app.ui.studio_dock = None;
        } else if let Some(allowed) = studio.panels() {
            let open: Vec<String> = crate::panel_docking::layout_of(&app.ui)
                .panels()
                .into_iter()
                .filter(|p| !is_chrome(p) && !allowed.contains(&p.as_str()))
                .cloned()
                .collect();
            if !open.is_empty() {
                let ctx = app.ui_ctx.clone();
                crate::panel_docking::apply(app, ctx.as_ref(), open.into_iter().map(Action::close).collect())?;
            }
        }
        app.ui.studio = studio;
        if studio == Studio::Pixel {
            if let Err(e) = crate::panel_docking::reveal_panel(app, "pixel") {
                app.status(e);
            }
            let floats = crate::panel_docking::floating_window(crate::panel_docking::layout_of(&app.ui), "pixel").is_some();
            if floats {
                app.run("window.panel.dock", json!({"panel": "pixel", "onto": "layers"})).ok();
            }
        }
        if studio == Studio::Layout {
            for panel in ["pages", "styles"] {
                if let Err(e) = crate::panel_docking::reveal_panel(app, panel) {
                    app.status(e);
                }
                let floats = crate::panel_docking::floating_window(crate::panel_docking::layout_of(&app.ui), panel).is_some();
                if floats {
                    app.run("window.panel.dock", json!({"panel": panel, "onto": "layers"})).ok();
                }
            }
        }
        if studio == Studio::Motion {
            // The studio's own panels open beside the canvas; the document stays the same one.
            for panel in ["motion", "timeline"] {
                if let Err(e) = crate::panel_docking::reveal_panel(app, panel) {
                    app.status(e);
                }
            }
            // Motion goes with the other panels; the timeline goes under the canvas.
            let motion_floats = crate::panel_docking::floating_window(crate::panel_docking::layout_of(&app.ui), "motion").is_some();
            if motion_floats {
                app.run("window.panel.dock", json!({"panel": "motion", "onto": "layers"})).ok();
            }
            let timeline_floats = crate::panel_docking::floating_window(crate::panel_docking::layout_of(&app.ui), "timeline").is_some();
            if timeline_floats {
                app.run("window.panel.dock", json!({"panel": "timeline", "anchor": crate::panel_docking::CANVAS, "zone": "bottom"})).map_err(|e| app.status(e)).ok();
            }
        }
        // A tool this studio does not have cannot stay the active one.
        if !keeps_tool(studio, app.session.tool_id()) {
            app.run("tool.select", json!({"tool": "selection"})).ok();
        }
    }
    match studio.note() {
        Some(note) => app.status(tl!(note).to_string()),
        // The last studio's note no longer applies.
        None => app.status(String::new()),
    }
    Ok(info(studio))
}

fn info(studio: Studio) -> Value {
    json!({
        "studio": studio.id(),
        "tools": studio.tools(),
        "panels": studio.panels(),
        "working": matches!(studio, Studio::Vector | Studio::Pixel | Studio::Layout | Studio::Motion),
        "note": studio.note(),
    })
}

/// `app.studio {studio?}`: switches, or only reads the current studio without a parameter.
pub(crate) fn command(app: &mut BrumApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if id != "app.studio" {
        return None;
    }
    Some(match p.get("studio").and_then(Value::as_str) {
        None => Ok(info(app.ui.studio)),
        Some(s) => match Studio::from_id(s) {
            Some(studio) => switch(app, studio),
            None => Err("studio must be one of vector, pixel, layout, motion".to_string()),
        },
    })
}

/// The buttons of the switch. An unfinished studio's note goes to the status bar when picked
/// ([`switch`]), where it can't squeeze the buttons and menus.
pub(crate) fn switcher(app: &mut BrumApp, ui: &mut egui::Ui) {
    use craft::ui::buttons::ToggleButton;
    use craft::ui::contract::{Bind, Props as _, Show as _};
    let current = app.ui.studio;
    let mut chosen = None;
    {
        for studio in Studio::ALL {
            let mut on = studio == current;
            ToggleButton::new(tl!(studio.label()), Bind::bound(&mut on)).show(ui);
            if on && studio != current {
                chosen = Some(studio);
            }
        }
    }
    if let Some(studio) = chosen {
        if let Err(e) = switch(app, studio) {
            app.status(e);
        }
    }
}

impl BrumApp {
    /// The id of the current studio (`vector`, `pixel`, `layout` or `motion`), for hosts that keep it.
    pub fn studio_id(&self) -> &'static str {
        self.ui.studio.id()
    }
}
