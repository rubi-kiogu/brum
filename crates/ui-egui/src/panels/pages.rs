//! The Layout studio's Pages panel (Window › Pages): the pages and their order, page setup (margins, columns,
//! guides), master pages and their automatic page numbers, stories that flow through linked frames (with the
//! overset warning), and image frames. Every button runs a `layout.*` command.

use egui::{Button, ComboBox, DragValue, Ui};
use serde_json::{Value, json};

use craft::ui::contract::{Politeness, announce};

use crate::BrumApp;

pub const ID: &str = "pages";

/// Bloom, the colour for errors only: text that does not fit its frames is an error to fix.
const BLOOM: egui::Color32 = egui::Color32::from_rgb(0xe9, 0x6d, 0x7f);

/// What the panel keeps while the window is open; none of it is part of the document.
#[derive(Clone, Debug)]
pub struct PagesUi {
    /// The selected page (0-based).
    pub page: usize,
    pub margins: [f64; 4],
    pub columns: u32,
    pub gutter: f64,
    pub h_guide: f64,
    pub v_guide: f64,
    pub all_pages: bool,
    pub story_columns: bool,
    pub story_text: String,
    pub fit: usize,
    /// What the fields were last read for: (document, revision, page).
    pub read_for: Option<(u64, u64, usize)>,
    pub overset: Vec<u64>,
    pub notice: String,
}

impl Default for PagesUi {
    fn default() -> Self {
        PagesUi {
            page: 0,
            margins: [36.0; 4],
            columns: 1,
            gutter: 12.0,
            h_guide: 72.0,
            v_guide: 72.0,
            all_pages: false,
            story_columns: false,
            story_text: String::new(),
            fit: 0,
            read_for: None,
            overset: vec![],
            notice: String::new(),
        }
    }
}

fn say(app: &mut BrumApp, ctx: &egui::Context, r: Result<Value, String>, done: &str) -> bool {
    let ok = r.is_ok();
    app.ui.pages.notice = match r {
        Ok(_) => done.to_string(),
        Err(e) => e,
    };
    announce(ctx, &app.ui.pages.notice.clone(), if ok { Politeness::Polite } else { Politeness::Assertive });
    ok
}

fn number(ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>) -> egui::Response {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        ui.add(DragValue::new(v).range(range).speed(0.5)).labelled_by(l.id)
    })
    .inner
}

pub fn show(app: &mut BrumApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else {
        super::empty_state(ui, "br-list-view", tl!("No document"), tl!("Open a document to lay out pages."));
        return;
    };
    let doc = st.doc.clone();
    let key = (st.uid, st.revision);
    let selected: Vec<brum_doc::NodeId> = st.selection.objects.iter().copied().collect();
    super::palette_visuals::apply(ui);
    let pages = doc.artboards.len();
    if app.ui.pages.page >= pages {
        app.ui.pages.page = pages.saturating_sub(1);
    }
    let cur = app.ui.pages.page;
    // The fields show the selected page's setup; they are read again when the document or the page changes.
    if app.ui.pages.read_for != Some((key.0, key.1, cur)) {
        let def = brum_doc::layout::PageSetup::new(0);
        let s = doc.artboards.get(cur).and_then(|a| doc.layout.page(a.id)).unwrap_or(&def);
        let p = &mut app.ui.pages;
        p.margins = [s.margins.top, s.margins.left, s.margins.bottom, s.margins.right];
        p.columns = s.columns;
        p.gutter = s.gutter;
        p.overset = brum_engine::cmd::layout::overset_frames(&doc).into_iter().map(|n| n.0).collect();
        p.read_for = Some((key.0, key.1, cur));
    }
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.strong(tl!("Pages"));
        ui.label(tl!("Pages are the artboards, in order. Text flows through linked frames; masters give pages their repeating objects."));
        // Spreads: facing pages and where the first page sits.
        {
            let (mut facing, mut left, mut first) = (doc.layout.facing, doc.layout.start_left, f64::from(doc.layout.first_number.max(1)));
            let mut apply = false;
            apply |= ui.checkbox(&mut facing, tl!("Facing pages")).on_hover_text(tl!("Pages sit in spreads of two; a left-hand page's margins are mirrored")).changed();
            ui.add_enabled_ui(facing, |ui| {
                apply |= ui.checkbox(&mut left, tl!("First page starts a spread on the left")).changed();
            });
            let l = number(ui, tl!("First page number"), &mut first, 1.0..=100_000.0);
            apply |= l.changed() && (!l.dragged() || l.drag_stopped());
            if apply {
                let r = app.run("layout.document.setup", json!({ "facing": facing, "startOn": if left { "left" } else { "right" }, "firstNumber": first.round() as u64 }));
                say(app, &ctx, r, tl!("Changed the page layout."));
            }
        }
        // The page list.
        for (i, a) in doc.artboards.iter().enumerate() {
            let master = doc.layout.page(a.id).and_then(|p| p.master).and_then(|m| doc.layout.master(m)).map(|m| m.name.clone());
            let label = match master {
                Some(m) => format!("{}  {}  ({m})", i + 1, a.name),
                None => format!("{}  {}", i + 1, a.name),
            };
            let r = ui.selectable_label(i == cur, label);
            if r.clicked() {
                app.ui.pages.page = i;
                crate::panels::artboards::select(app, i);
                app.run("view.fitArtboard", json!({})).ok();
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add(Button::new(tl!("Add page"))).clicked() {
                let r = app.run("layout.page.add", json!({}));
                if say(app, &ctx, r, tl!("Added a page.")) {
                    app.ui.pages.page = pages;
                }
            }
            if crate::panels::palette_visuals::add_enabled(ui, pages > 1, Button::new(tl!("Delete page"))).on_hover_text(tl!("Deletes the page and the objects on it")).clicked() {
                let r = app.run("layout.page.delete", json!({ "page": cur + 1 }));
                say(app, &ctx, r, tl!("Deleted the page."));
            }
            if crate::panels::palette_visuals::add_enabled(ui, cur > 0, Button::new(tl!("Move earlier"))).clicked() {
                let r = app.run("layout.page.move", json!({ "page": cur + 1, "to": cur }));
                if say(app, &ctx, r, tl!("Moved the page earlier.")) {
                    app.ui.pages.page = cur - 1;
                }
            }
            if crate::panels::palette_visuals::add_enabled(ui, cur + 1 < pages, Button::new(tl!("Move later"))).clicked() {
                let r = app.run("layout.page.move", json!({ "page": cur + 1, "to": cur + 2 }));
                if say(app, &ctx, r, tl!("Moved the page later.")) {
                    app.ui.pages.page = cur + 1;
                }
            }
        });
        ui.separator();
        // Page setup.
        ui.strong(format!("{} {}", tl!("Page setup, page"), cur + 1));
        let mut apply = false;
        {
            let p = &mut app.ui.pages;
            let mut changed = false;
            for (i, name) in [tl!("Top margin"), tl!("Left margin"), tl!("Bottom margin"), tl!("Right margin")].into_iter().enumerate() {
                let r = number(ui, name, &mut p.margins[i], 0.0..=2000.0);
                changed |= r.changed() && (r.drag_stopped() || r.lost_focus() || !r.dragged());
            }
            ui.horizontal(|ui| {
                let l = ui.label(tl!("Columns"));
                let mut c = p.columns;
                let r = ui.add(DragValue::new(&mut c).range(1..=24)).labelled_by(l.id);
                if r.changed() {
                    p.columns = c;
                    changed |= !r.dragged() || r.drag_stopped();
                }
            });
            let r = number(ui, tl!("Gutter"), &mut p.gutter, 0.0..=500.0);
            changed |= r.changed() && (r.drag_stopped() || r.lost_focus() || !r.dragged());
            ui.checkbox(&mut p.all_pages, tl!("Apply to all pages"));
            apply |= changed;
        }
        if apply {
            let p = app.ui.pages.clone();
            let mut params = json!({ "margins": p.margins, "columns": p.columns, "gutter": p.gutter });
            if p.all_pages {
                params["all"] = json!(true);
            } else {
                params["page"] = json!(cur + 1);
            }
            let r = app.run("layout.page.setup", params);
            say(app, &ctx, r, tl!("Changed the page setup."));
        }
        ui.horizontal_wrapped(|ui| {
            let l = ui.label(tl!("Guide across at"));
            ui.add(DragValue::new(&mut app.ui.pages.h_guide).range(0.0..=20000.0)).labelled_by(l.id);
            if ui.button(tl!("Add horizontal guide")).clicked() {
                let mut hg: Vec<f64> = doc.artboards.get(cur).and_then(|a| doc.layout.page(a.id)).map(|p| p.h_guides.clone()).unwrap_or_default();
                hg.push(app.ui.pages.h_guide);
                let r = app.run("layout.page.setup", json!({ "page": cur + 1, "hGuides": hg }));
                say(app, &ctx, r, tl!("Added a guide."));
            }
        });
        ui.horizontal_wrapped(|ui| {
            let l = ui.label(tl!("Guide down at"));
            ui.add(DragValue::new(&mut app.ui.pages.v_guide).range(0.0..=20000.0)).labelled_by(l.id);
            if ui.button(tl!("Add vertical guide")).clicked() {
                let mut vg: Vec<f64> = doc.artboards.get(cur).and_then(|a| doc.layout.page(a.id)).map(|p| p.v_guides.clone()).unwrap_or_default();
                vg.push(app.ui.pages.v_guide);
                let r = app.run("layout.page.setup", json!({ "page": cur + 1, "vGuides": vg }));
                say(app, &ctx, r, tl!("Added a guide."));
            }
            if ui.button(tl!("Clear guides")).clicked() {
                let r = app.run("layout.page.setup", json!({ "page": cur + 1, "hGuides": [], "vGuides": [] }));
                say(app, &ctx, r, tl!("Cleared the guides."));
            }
        });
        ui.separator();
        // Masters.
        ui.strong(tl!("Master pages"));
        let masters: Vec<(u32, String, usize)> = doc.layout.masters.iter().map(|m| (m.id, m.name.clone(), m.items.len())).collect();
        let on_page = doc.artboards.get(cur).and_then(|a| doc.layout.page(a.id)).and_then(|p| p.master);
        ui.horizontal_wrapped(|ui| {
            let shown = on_page.and_then(|m| masters.iter().find(|x| x.0 == m)).map_or_else(|| tl!("None").to_string(), |m| m.1.clone());
            ComboBox::from_label(tl!("Master on this page")).selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(on_page.is_none(), tl!("None")).clicked() {
                    let r = app.run("layout.master.apply", json!({ "page": cur + 1, "master": null }));
                    say(app, &ctx, r, tl!("Took the master off the page."));
                }
                for (id, name, _) in &masters {
                    if ui.selectable_label(on_page == Some(*id), name).clicked() {
                        let r = app.run("layout.master.apply", json!({ "page": cur + 1, "master": id }));
                        say(app, &ctx, r, tl!("Applied the master."));
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tl!("New master from this page")).clicked() {
                let r = app.run("layout.master.new", json!({ "fromPage": cur + 1 }));
                say(app, &ctx, r, tl!("Made a master page."));
            }
            if let Some(m) = on_page {
                if ui.button(tl!("Add page number to master")).on_hover_text(tl!("An automatic number at the bottom of every page that uses the master")).clicked() {
                    let r = app.run("layout.master.addPageNumber", json!({ "id": m }));
                    say(app, &ctx, r, tl!("Added the page number."));
                }
                if ui.button(tl!("Delete master")).clicked() {
                    let r = app.run("layout.master.delete", json!({ "id": m }));
                    say(app, &ctx, r, tl!("Deleted the master."));
                }
            }
        });
        for (_, name, n) in &masters {
            ui.label(format!("{name}: {n} {}", tl!("objects")));
        }
        // The objects of the master on this page: edit them (every page that uses the master follows), or make
        // one the page's own.
        if let Some(m) = on_page.and_then(|m| doc.layout.master(m)) {
            let page_setup = doc.artboards.get(cur).and_then(|a| doc.layout.page(a.id));
            for (k, it) in m.items.iter().enumerate() {
                let overridden = page_setup.is_some_and(|p| p.overrides.contains(&k));
                ui.horizontal_wrapped(|ui| match it {
                    brum_doc::layout::MasterItem::Text { text, .. } => {
                        let id = ui.id().with(("master-text", m.id, k));
                        let mut buf: String = ui.data_mut(|d| d.get_temp_mut_or_insert_with(id, || text.clone()).clone());
                        let l = ui.label(format!("{} {}", tl!("Master text"), k + 1));
                        let r = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(160.0)).labelled_by(l.id);
                        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
                        if r.lost_focus() && buf != *text {
                            let res = app.run("layout.master.setItem", json!({ "id": m.id, "item": k, "text": buf }));
                            say(app, &ctx, res, tl!("Changed the master text on every page that uses it."));
                        }
                    }
                    brum_doc::layout::MasterItem::Rect { .. } => {
                        ui.label(format!("{} {}", tl!("Master shape"), k + 1));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if overridden {
                        if ui.button(format!("{} {}", tl!("Restore master object"), k + 1)).clicked() {
                            let r = app.run("layout.master.restore", json!({ "page": cur + 1, "item": k }));
                            say(app, &ctx, r, tl!("The page follows the master again."));
                        }
                    } else if ui.button(format!("{} {}", tl!("Override master object"), k + 1)).on_hover_text(tl!("Make this object the page's own: later changes to the master leave it")).clicked() {
                        let r = app.run("layout.master.override", json!({ "page": cur + 1, "item": k }));
                        say(app, &ctx, r, tl!("The object is the page's own."));
                    }
                });
            }
        }
        ui.separator();
        // Stories.
        ui.strong(tl!("Stories"));
        let overset = app.ui.pages.overset.clone();
        for story in &doc.layout.stories {
            let last_over = story.frames.last().is_some_and(|f| overset.contains(&f.0));
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {} {}", story.name, story.frames.len(), tl!("frames")));
                if last_over {
                    ui.colored_label(BLOOM, tl!("Text does not fit: link another frame"));
                }
            });
        }
        ui.text_edit_singleline(&mut app.ui.pages.story_text).labelled_by(ui.label(tl!("Story text")).id);
        ui.checkbox(&mut app.ui.pages.story_columns, tl!("One frame per column"));
        ui.horizontal_wrapped(|ui| {
            if ui.button(tl!("New story on this page")).clicked() {
                let p = app.ui.pages.clone();
                let r = app.run("layout.story.new", json!({ "page": cur + 1, "columns": p.story_columns, "text": p.story_text }));
                say(app, &ctx, r, tl!("Made a story."));
            }
            let sel_story = selected.iter().find_map(|id| doc.layout.story_of(*id)).map(|s| (s.id, s.frames.len()));
            if crate::panels::palette_visuals::add_enabled(ui, sel_story.is_some(), Button::new(tl!("Link a new frame"))).on_hover_text(tl!("Adds a frame on the next page and flows the story into it")).clicked()
                && let Some((sid, _)) = sel_story
            {
                let next = (cur + 1).min(pages - 1);
                let live = doc
                    .artboards
                    .get(next)
                    .map(|a| brum_layout::geometry::live_area(a.rect, &brum_layout::geometry::for_side(doc.layout.page(a.id).unwrap_or(&brum_doc::layout::PageSetup::new(a.id)), doc.layout.is_left_hand(next))))
                    .unwrap_or(craft_geom::Rect::new(36.0, 36.0, 336.0, 436.0));
                let r = app.run("layout.story.link", json!({ "story": sid, "rect": [live.x0, live.y0, live.width(), live.height()] }));
                say(app, &ctx, r, tl!("Linked a frame."));
            }
            let unlink = selected.iter().find(|id| doc.layout.story_of(**id).is_some_and(|s| s.frames.len() > 1)).copied();
            if crate::panels::palette_visuals::add_enabled(ui, unlink.is_some(), Button::new(tl!("Unlink frame"))).clicked()
                && let Some(f) = unlink
            {
                let r = app.run("layout.story.unlink", json!({ "frame": f.0 }));
                say(app, &ctx, r, tl!("Unlinked the frame."));
            }
        });
        ui.separator();
        // Image frames.
        ui.strong(tl!("Image frames"));
        ui.horizontal_wrapped(|ui| {
            if ui.button(tl!("New image frame")).clicked() {
                let a = doc.artboards.get(cur).map(|a| a.rect).unwrap_or(craft_geom::Rect::new(0.0, 0.0, 612.0, 792.0));
                let r = app.run("layout.frame.image", json!({ "rect": [a.x0 + 72.0, a.y0 + 72.0, (a.width() - 144.0).max(40.0).min(240.0), 160.0] }));
                say(app, &ctx, r, tl!("Made an image frame."));
            }
        });
        let fits = brum_layout::fit::Fit::ALL;
        ComboBox::from_label(tl!("Fit")).selected_text(tl!(fits[app.ui.pages.fit].label())).show_ui(ui, |ui| {
            for (i, f) in fits.iter().enumerate() {
                if ui.selectable_label(app.ui.pages.fit == i, tl!(f.label())).clicked() {
                    app.ui.pages.fit = i;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let frame = selected.iter().find(|id| doc.node(**id).is_some_and(|n| matches!(n.kind, brum_doc::NodeKind::Group { clip: true, .. }) || matches!(n.kind, brum_doc::NodeKind::Path { .. }))).copied();
            let fit = fits[app.ui.pages.fit].id();
            if crate::panels::palette_visuals::add_enabled(ui, frame.is_some(), Button::new(tl!("Fit image to frame"))).clicked()
                && let Some(f) = frame
            {
                let r = app.run("layout.frame.fit", json!({ "id": f.0, "fit": fit }));
                say(app, &ctx, r, tl!("Fitted the image."));
            }
            // A frame (a rectangle) and a placed image selected together: the image goes into the frame.
            let image = selected.iter().find(|id| doc.node(**id).is_some_and(|n| matches!(n.kind, brum_doc::NodeKind::Image(_)))).copied();
            let rect = selected.iter().find(|id| doc.node(**id).is_some_and(|n| matches!(n.kind, brum_doc::NodeKind::Path { .. }))).copied();
            if crate::panels::palette_visuals::add_enabled(ui, image.is_some() && rect.is_some(), Button::new(tl!("Put selected image in selected frame"))).clicked()
                && let (Some(i), Some(f)) = (image, rect)
            {
                let r = app.run("layout.frame.place", json!({ "id": f.0, "imageId": i.0, "fit": fit }));
                say(app, &ctx, r, tl!("Put the image in the frame."));
            }
        });
        if !app.ui.pages.notice.is_empty() {
            ui.separator();
            if app.ui.pages.notice.contains("must") || app.ui.pages.notice.starts_with("layout.") {
                ui.colored_label(BLOOM, app.ui.pages.notice.clone());
            } else {
                ui.label(app.ui.pages.notice.clone());
            }
        }
    });
}
