//! The Layout studio's commands (`layout.*`): pages with margins, columns and guides, master pages, stories
//! that flow through linked frames, and image frames. Pages are the document's artboards; masters are made
//! again as ordinary locked objects on every page they are applied to, so every renderer and exporter reads
//! a laid-out document without knowing about Layout. Everything is one edit of the one document, so one
//! undo history serves every studio. Page numbers in this file are 1-based, as the Pages panel shows them.

use std::collections::HashSet;
use std::sync::Arc;

use brum_color::{Color, Paint};
use brum_doc::layout::{Layout, MasterAlign, MasterItem, MasterPage, Margins, PAGE_NUMBER, PageSetup, Story};
use brum_doc::{Appearance, Artboard, CharStyle, Document, ImageBlob, ImageObject, Justify, Node, NodeId, NodeKind, Shared, TextKind, TextObject, TextRun};
use brum_layout::fit::{self, Fit};
use craft_geom::{Affine, Point, Rect, shapes};
use serde_json::{Value, json};

use super::typecmd::refresh_bounds;
use super::{CommandSpec, EngineError, Result, Session, bad, checked_id, cmd, f64_or, has_doc, ok, str_param};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "layout.document.setup",
            "Document Setup (Pages)",
            ["Layout"],
            None,
            "{facing?: bool (pages in spreads of two, left-hand margins mirrored), startOn?: right|left (with facing: which side the first page is on; default right), firstNumber?: n (the first page's number)} pages are placed again, with their objects, and master page numbers follow",
            has_doc,
            document_setup
        ),
        cmd!(
            "layout.page.add",
            "Add Page",
            ["Layout"],
            None,
            "{count=1, width?, height? (points; default the last page's), master?: id|null (default the last page's)} → {pages, first}: new pages after the last one, with its margins, columns and guides",
            has_doc,
            page_add
        ),
        cmd!(
            "layout.page.delete",
            "Delete Page",
            ["Layout"],
            None,
            "{page} (1-based) delete the page and the objects on it; the pages after it close up. The last page cannot be deleted",
            has_doc,
            page_delete
        ),
        cmd!(
            "layout.page.move",
            "Move Page",
            ["Layout"],
            None,
            "{page, to} (1-based) move a page and the objects on it to another place in the order; the pages renumber",
            has_doc,
            page_move
        ),
        cmd!(
            "layout.page.setup",
            "Page Setup",
            ["Layout"],
            None,
            "{page?|pages?: [n…]|all?: bool (default the first page), margins?: {top, left, bottom, right}|[top, left, bottom, right], columns?: 1..24, gutter?, hGuides?: [heights from the page's top], vGuides?: [distances from its left edge]} set margins, columns and guides",
            has_doc,
            page_setup
        ),
        cmd!(
            query "layout.page.info",
            "Pages",
            ["Layout"],
            None,
            "{} → {pages: [{page, artboard, name, width, height, margins, columns, gutter, hGuides, vGuides, master}], masters: [{id, name, items}], stories: n}",
            has_doc,
            page_info
        ),
        cmd!(
            "layout.master.new",
            "New Master Page",
            ["Layout"],
            None,
            "{name?, fromPage?: n (take its margins and columns)} → {id}",
            has_doc,
            master_new
        ),
        cmd!(
            "layout.master.edit",
            "Edit Master Page",
            ["Layout"],
            None,
            "{id, name?, margins?, columns?, gutter?, items?: [{kind: \"rect\", rect: [x, y, w, h], fill: [r, g, b]}|{kind: \"text\", rect, text, size, color: [r, g, b], align?: left|center|right}] (the whole list; rects are from the page's top-left, and \"‹#›\" in text is the page number)} the pages it is applied to are made again",
            has_doc,
            master_edit
        ),
        cmd!(
            "layout.master.addPageNumber",
            "Add Page Number to Master",
            ["Layout"],
            None,
            "{id, align?: left|center|right (default center), size=10} add an automatic page number in the bottom margin",
            has_doc,
            master_page_number
        ),
        cmd!(
            "layout.master.setItem",
            "Edit Master Object",
            ["Layout"],
            None,
            "{id, item: index, text?, size?, color?, align?, rect?, fill?} change one object of a master; every page that follows it changes, except pages that made it their own",
            has_doc,
            master_set_item
        ),
        cmd!(
            "layout.master.override",
            "Override Master Object",
            ["Layout"],
            None,
            "{page, item?: index (default all)} makes the master's object on this page an ordinary object of the page: it can be moved and changed there, and later changes to the master leave it",
            has_doc,
            master_override
        ),
        cmd!(
            "layout.master.restore",
            "Restore Master Object",
            ["Layout"],
            None,
            "{page, item?: index (default all)} the page follows the master's object again (the page's own copy is deleted)",
            has_doc,
            master_restore
        ),
        cmd!("layout.master.delete", "Delete Master Page", ["Layout"], None, "{id} pages using it keep their objects' place and lose the master's objects", has_doc, master_delete),
        cmd!(
            "layout.master.apply",
            "Apply Master Page",
            ["Layout"],
            None,
            "{page?|pages?: [n…]|all?: bool (default the first page), master: id|null} the page takes the master's margins and columns and gets its objects (locked, on the Master items layer); null takes the master away",
            has_doc,
            master_apply
        ),
        cmd!(
            "layout.story.new",
            "New Story",
            ["Layout"],
            None,
            "{text?, frames?: [[x, y, w, h]…] (document points), page?: n (default 1: frames fill the page inside its margins, one per column when `columns` is true), columns?: bool, name?} → {story, frames: [ids]}: text flowing through linked frames",
            has_doc,
            story_new
        ),
        cmd!(
            "layout.story.setText",
            "Set Story Text",
            ["Layout"],
            None,
            "{story, text} replace the text of the story; it flows through its frames again",
            has_doc,
            story_set_text
        ),
        cmd!(
            "layout.story.link",
            "Link Frame to Story",
            ["Layout"],
            None,
            "{story, frame?: id (an area-type frame not in a story), rect?: [x, y, w, h] (a new empty frame), after?: id (default the last frame)} → {frame}: the story flows on into the frame",
            has_doc,
            story_link
        ),
        cmd!(
            "layout.story.unlink",
            "Unlink Frame",
            ["Layout"],
            None,
            "{frame} the frame leaves its story and keeps the text it shows; the story flows through the rest",
            has_doc,
            story_unlink
        ),
        cmd!(
            query "layout.story.info",
            "Stories",
            ["Layout"],
            None,
            "{story?} → {stories: [{story, name, frames: [ids], pages: [n…], chars, overset: bool, oversetBytes}]}",
            has_doc,
            story_info
        ),
        cmd!(
            "layout.frame.text",
            "Text Frame",
            ["Layout"],
            None,
            "{rect: [x, y, w, h], text?, name?} → {id, story}: an empty text frame that is a story of its own",
            has_doc,
            frame_text
        ),
        cmd!(
            "layout.frame.image",
            "Image Frame",
            ["Layout"],
            None,
            "{rect: [x, y, w, h], name?} → {id}: an empty frame to place an image in",
            has_doc,
            frame_image
        ),
        cmd!(
            "layout.frame.place",
            "Place Image in Frame",
            ["Layout"],
            None,
            "{id (an image frame), dataBase64?: PNG or JPEG bytes, key?: an image already in the document, fit=fill: fill|fit|stretch|center|frameToContent} → {id, width, height}",
            has_doc,
            frame_place
        ),
        cmd!(
            "layout.frame.fit",
            "Fit Image to Frame",
            ["Layout"],
            None,
            "{id (an image frame with an image), fit: fill|fit|stretch|center|frameToContent}",
            has_doc,
            frame_fit
        ),
        cmd!(
            "layout.style.setBase",
            "Base Style On",
            ["Layout"],
            None,
            "{kind: para|char, name, base: name|null} the style takes the base's attributes first, then its own; applying it uses both",
            has_doc,
            style_base
        ),
        cmd!(
            "layout.idml.export",
            "Export IDML…",
            ["Layout"],
            None,
            "{path?, name?} → {bytes, warnings, path | dataBase64}: the pages (size, margins, columns, guides) and text frames with their stories and threading, as an IDML package; everything else is named in warnings. Fonts, colours and styles are not written",
            has_doc,
            idml_export
        ),
        cmd!(
            "layout.idml.import",
            "Import IDML…",
            ["Layout"],
            None,
            "{path | dataBase64, replace?: bool (default: true when the document is one empty page)} → {pages, stories, warnings}: adds the package's pages, text frames (threaded as the package has them, with their text, plain) and empty image frames in one undo step; masters, shapes, styles and formatting are left out and named in warnings",
            has_doc,
            idml_import
        ),
    ]
}

// ---------- helpers ----------

fn text_of(d: &Document, id: NodeId) -> Option<&TextObject> {
    match d.node(id).map(|n| &n.kind) {
        Some(NodeKind::Text(t)) if matches!(t.kind, TextKind::Area { .. }) => Some(t),
        _ => None,
    }
}

fn rect_param(p: &Value, key: &str, c: &str) -> Result<Rect> {
    let a = p.get(key).and_then(Value::as_array).filter(|a| a.len() == 4).ok_or_else(|| bad(c, format!("`{key}` must be [x, y, width, height]")))?;
    let n: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite()).collect();
    if n.len() != 4 || n[2] <= 0.0 || n[3] <= 0.0 {
        return Err(bad(c, format!("`{key}` must be four finite numbers with a positive width and height")));
    }
    Ok(Rect::new(n[0], n[1], n[0] + n[2], n[1] + n[3]))
}

fn page_param(d: &Document, n: u64, c: &str) -> Result<usize> {
    let i = n as usize;
    if i == 0 || i > d.artboards.len() {
        return Err(bad(c, format!("no page {n}: the document has {} pages", d.artboards.len())));
    }
    Ok(i - 1)
}

/// The pages a command names: `page`, `pages` or `all`; the first page by default (as 0-based indices).
fn pages_param(d: &Document, p: &Value, c: &str) -> Result<Vec<usize>> {
    if p.get("all").and_then(Value::as_bool) == Some(true) {
        return Ok((0..d.artboards.len()).collect());
    }
    if let Some(list) = p.get("pages").and_then(Value::as_array) {
        let mut out = vec![];
        for v in list {
            out.push(page_param(d, v.as_u64().ok_or_else(|| bad(c, "`pages` are page numbers"))?, c)?);
        }
        return Ok(out);
    }
    let n = p.get("page").and_then(Value::as_u64).unwrap_or(1);
    Ok(vec![page_param(d, n, c)?])
}

/// The page whose rectangle holds the centre of `r`.
fn page_at(d: &Document, r: Rect) -> Option<usize> {
    let c = r.center();
    d.artboards.iter().position(|a| a.rect.contains(c))
}

/// The objects whose centre lies on `rect` (the page art; ruler guides are not art).
fn objects_on(d: &Document, rect: Rect) -> Vec<NodeId> {
    fn rec(d: &Document, nodes: &[Arc<Node>], rect: Rect, out: &mut Vec<NodeId>) {
        for n in nodes {
            match &n.kind {
                NodeKind::Layer { children, .. } => rec(d, children, rect, out),
                NodeKind::RulerGuide { .. } => {}
                _ => {
                    if let Some(b) = d.bounds_of(&[n.id], false)
                        && rect.contains(b.center())
                    {
                        out.push(n.id);
                    }
                }
            }
        }
    }
    let mut out = vec![];
    rec(d, &d.layers, rect, &mut out);
    out
}

fn shift(d: &mut Document, ids: &[NodeId], dx: f64, dy: f64) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    for id in ids {
        if let Some(n) = d.node_mut(*id) {
            n.transform(Affine::translate((dx, dy)), false);
        }
    }
}

/// Puts the pages side by side again in their order (the artboards' order), carrying each page's objects.
fn relayout(d: &mut Document) {
    if d.artboards.is_empty() {
        return;
    }
    let rects: Vec<Rect> = d.artboards.iter().map(|a| a.rect).collect();
    let members: Vec<Vec<NodeId>> = rects.iter().map(|r| objects_on(d, *r)).collect();
    let mut x = rects.iter().map(|r| r.x0).fold(f64::INFINITY, f64::min);
    for (i, r) in rects.iter().enumerate() {
        // Facing pages touch their spread's other page; spreads have the gap between them.
        if i > 0 {
            x += page_gap(&d.layout, i);
        }
        let (dx, w) = (x - r.x0, r.width());
        shift(d, &members[i], dx, 0.0);
        d.artboards[i].rect = Rect::new(x, r.y0, x + w, r.y1);
        x += w;
    }
}

/// The space before page `i` (0-based): none between the two pages of a spread, else the artboard gap.
pub(crate) fn page_gap(l: &Layout, i: usize) -> f64 {
    if i > 0 && l.facing && l.is_left_hand(i - 1) { 0.0 } else { brum_doc::ARTBOARD_GAP }
}

fn activate(d: &mut Document) {
    if !d.layout.active {
        d.layout.active = true;
    }
    // Every page has a setup, so the panel and the file agree on what a page holds.
    let ids: Vec<u32> = d.artboards.iter().map(|a| a.id).collect();
    for id in ids {
        if d.layout.page(id).is_none() {
            d.layout.page_mut(id);
        }
    }
}

const MASTER_LAYER: &str = "Master items";

fn master_layer(d: &mut Document) -> Result<NodeId> {
    let found = d.layers.iter().find(|n| n.name.as_deref() == Some(MASTER_LAYER) && n.is_layer()).map(|n| n.id);
    if let Some(id) = found {
        return Ok(id);
    }
    let id = d.alloc_id();
    let mut n = Node::new(id, NodeKind::Layer { color: brum_doc::LayerColor::Preset(2), template: false, printable: true, children: vec![], clip: false, preview: true, dim_images: None });
    n.name = Some(MASTER_LAYER.to_string());
    n.locked = true;
    d.insert(None, 0, n)?;
    Ok(id)
}

fn solid(rgb: [u8; 3]) -> Paint {
    Paint::solid(Color::rgb8(rgb[0], rgb[1], rgb[2]))
}

fn master_node(d: &mut Document, item: &MasterItem, page: Rect, number: usize) -> Node {
    let id = d.alloc_id();
    let mut node = match item {
        MasterItem::Rect { rect, fill } => {
            let r = Rect::new(page.x0 + rect[0], page.y0 + rect[1], page.x0 + rect[0] + rect[2], page.y0 + rect[1] + rect[3]);
            let mut n = Node::new(id, NodeKind::Path { path: shapes::rectangle(r), rule: Default::default(), live: None, clipping: false, guide: false });
            n.appearance = Shared::new(Appearance::basic(solid(*fill), Paint::None, 0.0));
            n
        }
        MasterItem::Text { rect, text, size, color, align } => {
            let text = text.replace(PAGE_NUMBER, &number.to_string());
            let style = CharStyle { size: *size, fill: solid(*color), ..CharStyle::default() };
            let mut t = TextObject::point(Point::ZERO, &text, style);
            t.kind = TextKind::Area { frame: shapes::rectangle(Rect::new(0.0, 0.0, rect[2], rect[3])) };
            t.xf = Affine::translate((page.x0 + rect[0], page.y0 + rect[1]));
            t.para.justify = match align {
                MasterAlign::Left => Justify::Left,
                MasterAlign::Center => Justify::Center,
                MasterAlign::Right => Justify::Right,
            };
            refresh_bounds(&mut t);
            Node::new(id, NodeKind::Text(Box::new(t)))
        }
    };
    node.locked = true;
    node.name = Some("Master item".to_string());
    node
}

/// Makes every page's master objects again (after a master, a page's master or the page order changed, so the
/// page numbers in them are right).
pub(crate) fn rebuild_masters(d: &mut Document) -> Result<()> {
    let old: Vec<NodeId> = d.layout.pages.iter().flat_map(|p| p.master_items.iter().copied()).collect();
    for id in old {
        let _ = d.remove(id);
    }
    for p in &mut d.layout.pages {
        if !p.master_items.is_empty() {
            p.master_items.clear();
        }
    }
    let layout: Layout = (*d.layout).clone();
    let uses_master = layout.pages.iter().any(|p| p.master.and_then(|m| layout.master(m)).is_some());
    if !uses_master {
        return Ok(());
    }
    let layer = master_layer(d)?;
    let boards: Vec<(u32, Rect)> = d.artboards.iter().map(|a| (a.id, a.rect)).collect();
    for (i, (ab, rect)) in boards.into_iter().enumerate() {
        let Some(m) = layout.page(ab).and_then(|p| p.master).and_then(|m| layout.master(m)) else { continue };
        let mut made = vec![];
        let skip = layout.page(ab).map(|p| p.overrides.clone()).unwrap_or_default();
        for (k, item) in m.items.iter().enumerate() {
            if skip.contains(&k) {
                continue;
            }
            let n = master_node(d, item, rect, layout.page_number(i));
            made.push(d.insert(Some(layer), usize::MAX, n)?);
        }
        d.layout.page_mut(ab).master_items = made;
    }
    Ok(())
}

fn frame_text_object(rect: Rect, style: CharStyle, text: &str) -> TextObject {
    let mut t = TextObject::point(Point::ZERO, text, style);
    t.kind = TextKind::Area { frame: shapes::rectangle(Rect::new(0.0, 0.0, rect.width(), rect.height())) };
    t.xf = Affine::translate((rect.x0, rect.y0));
    t.dynamic_text = false;
    refresh_bounds(&mut t);
    t
}

fn add_text_frame(d: &mut Document, rect: Rect, style: CharStyle, text: &str) -> Result<NodeId> {
    let id = d.alloc_id();
    let mut n = Node::new(id, NodeKind::Text(Box::new(frame_text_object(rect, style, text))));
    n.name = Some("Text frame".to_string());
    Ok(d.insert(d.default_layer(), usize::MAX, n)?)
}

/// A node, copied, so the thread passes see it as changed and flow it again.
fn touch(d: &mut Document, id: NodeId) {
    if let Some(n) = d.node_mut(id) {
        let copy = n.clone();
        *n = copy;
    }
}

fn story_name(l: &Layout) -> String {
    format!("Story {}", l.stories.len() + 1)
}

/// After every edit: a story's saved text follows what its frames show (typing in a frame changes the story),
/// its frame list follows the thread, and in a document set up for layout every area-type frame is in a story.
pub(crate) fn sync_stories(d: &mut Document) {
    if !d.layout.active && d.layout.stories.is_empty() {
        return;
    }
    let mut layout: Layout = (*d.layout).clone();
    let master: HashSet<NodeId> = layout.pages.iter().flat_map(|p| p.master_items.iter().copied()).collect();
    let mut in_story: HashSet<NodeId> = HashSet::new();
    for st in &mut layout.stories {
        let live: Vec<NodeId> = st.frames.iter().copied().filter(|id| text_of(d, *id).is_some()).collect();
        let frames: Vec<NodeId> = match live.first().and_then(|f| d.text_threads.iter().find(|t| t.contains(f))) {
            Some(thread) => thread.iter().copied().filter(|id| text_of(d, *id).is_some()).collect(),
            None => live,
        };
        let refs: Vec<&TextObject> = frames.iter().filter_map(|id| text_of(d, *id)).collect();
        if !refs.is_empty() {
            let runs = brum_text::thread::story(&refs);
            let paras = brum_text::thread::story_paras(&refs, &vec![false; refs.len()]);
            if st.fragment.runs != runs || st.fragment.paras != paras {
                st.fragment.runs = runs;
                st.fragment.paras = paras;
            }
        }
        in_story.extend(frames.iter().copied());
        st.frames = frames;
    }
    layout.stories.retain(|s| !s.frames.is_empty());
    if layout.active {
        let mut orphans = vec![];
        d.walk(|n| {
            if let NodeKind::Text(t) = &n.kind
                && matches!(t.kind, TextKind::Area { .. })
                && !in_story.contains(&n.id)
                && !master.contains(&n.id)
            {
                orphans.push(n.id);
            }
        });
        for id in orphans {
            let Some(t) = text_of(d, id) else { continue };
            let sid = layout.alloc_id();
            let fragment = brum_doc::TypeFragment { runs: t.runs.clone(), paras: t.paragraph_styles(), ruby: t.ruby.clone() };
            let name = story_name(&layout);
            layout.stories.push(Story { id: sid, name, fragment, frames: vec![id] });
        }
    }
    if layout != *d.layout {
        *d.layout = layout;
    }
}

// ---------- pages ----------

fn page_add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.page.add";
    let count = f64_or(p, "count", 1.0).clamp(1.0, 200.0) as usize;
    let d0 = &s.doc()?.doc;
    let last = d0.artboards.last().map(|a| a.rect).unwrap_or(Rect::new(0.0, 0.0, 612.0, 792.0));
    let (w, h) = (f64_or(p, "width", last.width()), f64_or(p, "height", last.height()));
    if !(w >= 1.0 && h >= 1.0 && w <= 14_400.0 && h <= 14_400.0) {
        return Err(bad(C, "`width` and `height` must be between 1 and 14400 points"));
    }
    let last_setup = d0.artboards.last().and_then(|a| d0.layout.page(a.id)).cloned();
    let master = match p.get("master") {
        Some(Value::Null) => None,
        Some(v) => Some(v.as_u64().ok_or_else(|| bad(C, "`master` is a master page id or null"))? as u32),
        None => last_setup.as_ref().and_then(|l| l.master),
    };
    if let Some(m) = master
        && d0.layout.master(m).is_none()
    {
        return Err(bad(C, format!("no master page {m}")));
    }
    let first = d0.artboards.len() + 1;
    s.edit("Add Page", |d, _| {
        activate(d);
        for _ in 0..count {
            let r = d.artboards.last().map(|a| a.rect).unwrap_or(last);
            let gap = page_gap(&d.layout, d.artboards.len());
            let rect = Rect::new(r.x1 + gap, r.y0, r.x1 + gap + w, r.y0 + h);
            let id = d.next_artboard_id();
            let name = format!("Page {}", d.artboards.len() + 1);
            d.artboards.push(Artboard {
                id,
                name,
                rect,
                locked: false,
                show_center_mark: false,
                show_cross_hairs: false,
                show_video_safe_areas: false,
                video_ruler_pixel_aspect_ratio: 1.0,
                color: None,
                guide_label: None,
            });
            let mut setup = PageSetup::new(id);
            if let Some(l) = &last_setup {
                setup.margins = l.margins;
                setup.columns = l.columns;
                setup.gutter = l.gutter;
                setup.h_guides = l.h_guides.clone();
                setup.v_guides = l.v_guides.clone();
            }
            setup.master = master;
            d.layout.pages.push(setup);
        }
        rebuild_masters(d)?;
        Ok(())
    })?;
    Ok(json!({ "pages": s.doc()?.doc.artboards.len(), "first": first }))
}

fn page_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.page.delete";
    let d0 = &s.doc()?.doc;
    let i = page_param(d0, p.get("page").and_then(Value::as_u64).unwrap_or(0), C)?;
    if d0.artboards.len() < 2 {
        return Err(bad(C, "a document keeps at least one page"));
    }
    let ab = d0.artboards[i].clone();
    let objects = objects_on(d0, ab.rect);
    s.edit("Delete Page", |d, sel| {
        for id in &objects {
            if d.node(*id).is_some() {
                let _ = d.remove(*id);
                sel.remove(*id);
            }
        }
        super::layer::remove_artboards(d, sel, &[i])?;
        d.layout.pages.retain(|pg| pg.artboard != ab.id);
        relayout(d);
        rebuild_masters(d)?;
        Ok(())
    })?;
    ok()
}

fn page_move(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.page.move";
    let d0 = &s.doc()?.doc;
    let from = page_param(d0, p.get("page").and_then(Value::as_u64).unwrap_or(0), C)?;
    let to = page_param(d0, p.get("to").and_then(Value::as_u64).unwrap_or(0), C)?;
    if from == to {
        return ok();
    }
    s.edit("Move Page", |d, _| {
        let a = d.artboards.remove(from);
        d.artboards.insert(to, a);
        relayout(d);
        rebuild_masters(d)?;
        Ok(())
    })?;
    ok()
}

fn margins_of(v: &Value, c: &str) -> Result<Margins> {
    let num = |x: &Value| x.as_f64().filter(|n| n.is_finite() && (0.0..=5000.0).contains(n));
    let bad_m = || bad(c, "`margins` is {top, left, bottom, right} or [top, left, bottom, right], each 0 to 5000 points");
    if let Some(a) = v.as_array() {
        let n: Vec<f64> = a.iter().filter_map(num).collect();
        return if n.len() == 4 { Ok(Margins { top: n[0], left: n[1], bottom: n[2], right: n[3] }) } else { Err(bad_m()) };
    }
    let get = |k: &str| v.get(k).and_then(num);
    match (get("top"), get("left"), get("bottom"), get("right")) {
        (Some(top), Some(left), Some(bottom), Some(right)) => Ok(Margins { top, left, bottom, right }),
        _ => Err(bad_m()),
    }
}

fn guides_of(v: &Value, c: &str) -> Result<Vec<f64>> {
    let a = v.as_array().ok_or_else(|| bad(c, "guides are a list of numbers"))?;
    if a.len() > 200 {
        return Err(bad(c, "at most 200 guides"));
    }
    a.iter().map(|x| x.as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad(c, "guides are finite numbers"))).collect()
}

fn page_setup(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.page.setup";
    let d0 = &s.doc()?.doc;
    let pages = pages_param(d0, p, C)?;
    let ids: Vec<u32> = pages.iter().map(|i| d0.artboards[*i].id).collect();
    let margins = p.get("margins").map(|v| margins_of(v, C)).transpose()?;
    let columns = p.get("columns").map(|v| v.as_u64().filter(|n| (1..=24).contains(n)).ok_or_else(|| bad(C, "`columns` is 1 to 24"))).transpose()?;
    let gutter = p.get("gutter").map(|v| v.as_f64().filter(|n| n.is_finite() && (0.0..=1000.0).contains(n)).ok_or_else(|| bad(C, "`gutter` is 0 to 1000 points"))).transpose()?;
    let hg = p.get("hGuides").map(|v| guides_of(v, C)).transpose()?;
    let vg = p.get("vGuides").map(|v| guides_of(v, C)).transpose()?;
    s.edit("Page Setup", |d, _| {
        activate(d);
        for id in ids {
            let pg = d.layout.page_mut(id);
            if margins.is_some() || columns.is_some() || gutter.is_some() {
                pg.own_setup = true;
            }
            if let Some(m) = margins {
                pg.margins = m;
            }
            if let Some(c) = columns {
                pg.columns = c as u32;
            }
            if let Some(g) = gutter {
                pg.gutter = g;
            }
            if let Some(h) = &hg {
                pg.h_guides = h.clone();
            }
            if let Some(v) = &vg {
                pg.v_guides = v.clone();
            }
        }
        Ok(())
    })?;
    ok()
}

fn margins_json(m: &Margins) -> Value {
    json!({ "top": m.top, "left": m.left, "bottom": m.bottom, "right": m.right })
}

fn page_info(s: &mut Session, _: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let def = PageSetup::new(0);
    let pages: Vec<Value> = d
        .artboards
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let st = d.layout.page(a.id).unwrap_or(&def);
            json!({
                "page": i + 1, "artboard": a.id, "name": a.name, "width": a.rect.width(), "height": a.rect.height(),
                "margins": margins_json(&st.margins), "columns": st.columns, "gutter": st.gutter,
                "hGuides": st.h_guides, "vGuides": st.v_guides, "master": st.master,
            })
        })
        .collect();
    let masters: Vec<Value> = d.layout.masters.iter().map(|m| json!({ "id": m.id, "name": m.name, "margins": margins_json(&m.margins), "columns": m.columns, "items": m.items })).collect();
    Ok(json!({ "pages": pages, "masters": masters, "stories": d.layout.stories.len(), "active": d.layout.active }))
}

// ---------- master pages ----------

fn master_id(d: &Document, p: &Value, c: &str) -> Result<u32> {
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(c, "`id` is a master page id"))? as u32;
    d.layout.master(id).ok_or_else(|| bad(c, format!("no master page {id}")))?;
    Ok(id)
}

fn master_new(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.new";
    let d0 = &s.doc()?.doc;
    let from = p.get("fromPage").and_then(Value::as_u64).map(|n| page_param(d0, n, C)).transpose()?.and_then(|i| d0.layout.page(d0.artboards[i].id).cloned());
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let id = s.edit("New Master Page", |d, _| {
        activate(d);
        let id = d.layout.alloc_id();
        let n = d.layout.masters.len();
        let mut m = MasterPage { id, name: name.unwrap_or_else(|| format!("{}-Master", (b'A' + (n % 26) as u8) as char)), margins: Margins::default(), columns: 1, gutter: 12.0, items: vec![] };
        if let Some(f) = from {
            m.margins = f.margins;
            m.columns = f.columns;
            m.gutter = f.gutter;
        }
        d.layout.masters.push(m);
        Ok(id)
    })?;
    Ok(json!({ "id": id }))
}

fn master_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.edit";
    let id = master_id(&s.doc()?.doc, p, C)?;
    let margins = p.get("margins").map(|v| margins_of(v, C)).transpose()?;
    let columns = p.get("columns").map(|v| v.as_u64().filter(|n| (1..=24).contains(n)).ok_or_else(|| bad(C, "`columns` is 1 to 24"))).transpose()?;
    let gutter = p.get("gutter").and_then(Value::as_f64).filter(|g| g.is_finite() && *g >= 0.0);
    let items: Option<Vec<MasterItem>> = match p.get("items") {
        None => None,
        Some(v) => Some(serde_json::from_value(v.clone()).map_err(|e| bad(C, format!("`items`: {e}")))?),
    };
    if items.as_ref().is_some_and(|i| i.len() > 100) {
        return Err(bad(C, "a master page holds at most 100 objects"));
    }
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    s.edit("Edit Master Page", |d, _| {
        if let Some(m) = d.layout.masters.iter_mut().find(|m| m.id == id) {
            if let Some(n) = name {
                m.name = n;
            }
            if let Some(v) = margins {
                m.margins = v;
            }
            if let Some(c) = columns {
                m.columns = c as u32;
            }
            if let Some(g) = gutter {
                m.gutter = g;
            }
            if let Some(i) = items {
                m.items = i;
            }
        }
        // Pages that use it take its margins and columns, and its objects again.
        let m = d.layout.master(id).cloned();
        if let Some(m) = m {
            for pg in d.layout.pages.iter_mut().filter(|pg| pg.master == Some(id) && !pg.own_setup) {
                pg.margins = m.margins;
                pg.columns = m.columns;
                pg.gutter = m.gutter;
            }
        }
        rebuild_masters(d)?;
        Ok(())
    })?;
    ok()
}

fn master_page_number(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.addPageNumber";
    let d0 = &s.doc()?.doc;
    let id = master_id(d0, p, C)?;
    let first = d0.artboards.first().map(|a| a.rect).unwrap_or(Rect::new(0.0, 0.0, 612.0, 792.0));
    let align = match str_param(p, "align").unwrap_or("center") {
        "left" => MasterAlign::Left,
        "right" => MasterAlign::Right,
        "center" => MasterAlign::Center,
        _ => return Err(bad(C, "`align` is left, center or right")),
    };
    let size = f64_or(p, "size", 10.0).clamp(4.0, 200.0);
    s.edit("Add Page Number to Master", |d, _| {
        let Some(m) = d.layout.masters.iter_mut().find(|m| m.id == id) else { return Ok(()) };
        let (l, r, b) = (m.margins.left, m.margins.right, m.margins.bottom);
        let h = size * 1.6;
        m.items.push(MasterItem::Text {
            rect: [l, first.height() - b.max(h) + (b.max(h) - h) / 2.0, (first.width() - l - r).max(20.0), h],
            text: PAGE_NUMBER.to_string(),
            size,
            color: [0x2d, 0x28, 0x25],
            align,
        });
        rebuild_masters(d)?;
        Ok(())
    })?;
    ok()
}

fn master_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.delete";
    let id = master_id(&s.doc()?.doc, p, C)?;
    s.edit("Delete Master Page", |d, _| {
        d.layout.masters.retain(|m| m.id != id);
        for pg in d.layout.pages.iter_mut().filter(|pg| pg.master == Some(id)) {
            pg.master = None;
        }
        rebuild_masters(d)?;
        Ok(())
    })?;
    ok()
}

fn master_apply(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.apply";
    let d0 = &s.doc()?.doc;
    let pages = pages_param(d0, p, C)?;
    let ids: Vec<u32> = pages.iter().map(|i| d0.artboards[*i].id).collect();
    let master = match p.get("master") {
        Some(Value::Null) => None,
        Some(v) => {
            let m = v.as_u64().ok_or_else(|| bad(C, "`master` is a master page id or null"))? as u32;
            d0.layout.master(m).ok_or_else(|| bad(C, format!("no master page {m}")))?;
            Some(m)
        }
        None => return Err(bad(C, "give `master`: an id, or null to take the master away")),
    };
    s.edit("Apply Master Page", |d, _| {
        activate(d);
        let m = master.and_then(|m| d.layout.master(m)).cloned();
        for id in ids {
            let pg = d.layout.page_mut(id);
            pg.master = master;
            pg.overrides.clear();
            pg.own_setup = false;
            if let Some(m) = &m {
                pg.margins = m.margins;
                pg.columns = m.columns;
                pg.gutter = m.gutter;
            }
        }
        rebuild_masters(d)?;
        Ok(())
    })?;
    ok()
}

// ---------- stories ----------

fn story_new(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.story.new";
    let d0 = &s.doc()?.doc;
    let rects: Vec<Rect> = match p.get("frames").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => {
            let mut v = vec![];
            for f in list.iter().take(200) {
                v.push(rect_param(&json!({ "r": f }), "r", C)?);
            }
            v
        }
        _ => {
            let i = page_param(d0, p.get("page").and_then(Value::as_u64).unwrap_or(1), C)?;
            let ab = &d0.artboards[i];
            let def = PageSetup::new(ab.id);
            let setup = brum_layout::geometry::for_side(d0.layout.page(ab.id).unwrap_or(&def), d0.layout.is_left_hand(i));
            let setup = &setup;
            if p.get("columns").and_then(Value::as_bool) == Some(true) {
                brum_layout::geometry::columns(ab.rect, setup)
            } else {
                vec![brum_layout::geometry::live_area(ab.rect, setup)]
            }
        }
    };
    let text = str_param(p, "text").unwrap_or("").to_string();
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let (sid, frames) = s.edit("New Story", |d, sel| {
        activate(d);
        let mut ids = vec![];
        for (i, r) in rects.iter().enumerate() {
            ids.push(add_text_frame(d, *r, CharStyle::default(), if i == 0 { &text } else { "" })?);
        }
        if ids.len() >= 2 {
            d.text_threads.push(ids.clone());
            for id in &ids {
                touch(d, *id);
            }
        }
        let sid = d.layout.alloc_id();
        let nm = name.unwrap_or_else(|| format!("Story {}", d.layout.stories.len() + 1));
        d.layout.stories.push(Story { id: sid, name: nm, fragment: Default::default(), frames: ids.clone() });
        sel.set(ids.iter().copied());
        Ok((sid, ids))
    })?;
    Ok(json!({ "story": sid, "frames": frames.iter().map(|i| i.0).collect::<Vec<_>>() }))
}

fn story_param(d: &Document, p: &Value, c: &str) -> Result<u32> {
    let id = p.get("story").and_then(Value::as_u64).ok_or_else(|| bad(c, "`story` is a story id (layout.story.info lists them)"))? as u32;
    d.layout.story(id).ok_or_else(|| bad(c, format!("no story {id}")))?;
    Ok(id)
}

fn story_set_text(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.story.setText";
    let d0 = &s.doc()?.doc;
    let sid = story_param(d0, p, C)?;
    let text = str_param(p, "text").ok_or_else(|| bad(C, "`text` is the new text"))?.to_string();
    if text.len() > 8 << 20 {
        return Err(bad(C, "a story holds at most 8 MB of text"));
    }
    s.edit("Set Story Text", |d, _| {
        let frames = d.layout.story(sid).map(|st| st.frames.clone()).unwrap_or_default();
        let live: Vec<NodeId> = frames.into_iter().filter(|id| text_of(d, *id).is_some()).collect();
        let Some(first) = live.first().copied() else { return Ok(()) };
        let style = text_of(d, first).and_then(|t| t.runs.first().map(|r| r.style.clone())).unwrap_or_default();
        for (i, id) in live.iter().enumerate() {
            if let Some(NodeKind::Text(t)) = d.node_mut(*id).map(|n| &mut n.kind) {
                t.runs = vec![TextRun::new(if i == 0 { text.clone() } else { String::new() }, style.clone())];
                t.ruby.clear();
                let para = t.para_at(0).clone();
                t.set_all_paras(para);
                refresh_bounds(t);
            }
        }
        if live.len() >= 2 && !d.text_threads.iter().any(|t| t.contains(&live[0])) {
            d.text_threads.push(live.clone());
        }
        for id in &live {
            touch(d, *id);
        }
        Ok(())
    })?;
    ok()
}

fn story_link(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.story.link";
    let d0 = &s.doc()?.doc;
    let sid = story_param(d0, p, C)?;
    let existing = match p.get("frame") {
        Some(v) if !v.is_null() => {
            let id = checked_id(s, v, C)?;
            let d = &s.doc()?.doc;
            if text_of(d, id).is_none() {
                return Err(bad(C, "`frame` must be an area-type frame"));
            }
            if d.layout.story_of(id).is_some_and(|st| st.id != sid || d.layout.story(sid).is_some_and(|x| x.frames.len() > 1)) {
                return Err(bad(C, "that frame is in a story already: unlink it first"));
            }
            Some(id)
        }
        _ => None,
    };
    let rect = if existing.is_none() { Some(rect_param(p, "rect", C)?) } else { None };
    let after = p.get("after").filter(|v| !v.is_null()).map(|v| checked_id(s, v, C)).transpose()?;
    let id = s.edit("Link Frame to Story", |d, sel| {
        let frame = match (existing, rect) {
            (Some(id), _) => id,
            (None, Some(r)) => {
                let style = d.layout.story(sid).and_then(|st| st.frames.first().copied()).and_then(|f| text_of(d, f)).and_then(|t| t.runs.first().map(|r| r.style.clone())).unwrap_or_default();
                add_text_frame(d, r, style, "")?
            }
            _ => return Ok(NodeId(0)),
        };
        // The frame was its own story (adopted): it joins this one.
        d.layout.stories.retain(|st| !(st.id != sid && st.frames == [frame]));
        let frames = d.layout.story(sid).map(|st| st.frames.clone()).unwrap_or_default();
        let at = after.and_then(|a| frames.iter().position(|f| *f == a)).map_or(frames.len(), |i| i + 1);
        let mut nf = frames.clone();
        nf.retain(|f| *f != frame);
        nf.insert(at.min(nf.len()), frame);
        // One thread holds the story's frames in order.
        d.text_threads.retain(|t| !t.iter().any(|f| nf.contains(f)));
        d.text_threads.push(nf.clone());
        if let Some(st) = d.layout.stories.iter_mut().find(|st| st.id == sid) {
            st.frames = nf.clone();
        }
        for f in &nf {
            touch(d, *f);
        }
        sel.set([frame]);
        Ok(frame)
    })?;
    Ok(json!({ "frame": id.0 }))
}

fn story_unlink(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.story.unlink";
    let frame = checked_id(s, p.get("frame").unwrap_or(&Value::Null), C)?;
    let d0 = &s.doc()?.doc;
    let st = d0.layout.story_of(frame).ok_or_else(|| bad(C, "that frame is in no story"))?;
    if st.frames.len() < 2 {
        return Err(bad(C, "the frame is the only one of its story"));
    }
    let sid = st.id;
    s.edit("Unlink Frame", |d, _| {
        let rest: Vec<NodeId> = d.layout.story(sid).map(|st| st.frames.iter().copied().filter(|f| *f != frame).collect()).unwrap_or_default();
        d.text_threads.retain(|t| !t.contains(&frame));
        if rest.len() >= 2 {
            d.text_threads.retain(|t| !t.iter().any(|f| rest.contains(f)));
            d.text_threads.push(rest.clone());
        }
        if let Some(st) = d.layout.stories.iter_mut().find(|st| st.id == sid) {
            st.frames = rest.clone();
        }
        for f in &rest {
            touch(d, *f);
        }
        touch(d, frame);
        Ok(())
    })?;
    ok()
}

/// How much of the last frame's text does not fit it.
fn overset_bytes(d: &Document, frames: &[NodeId]) -> usize {
    let Some(t) = frames.last().and_then(|f| text_of(d, *f)) else { return 0 };
    let len: usize = t.runs.iter().map(|r| r.text.len()).sum();
    len.saturating_sub(brum_text::thread::shown_bytes(brum_text::FontDb::global(), t))
}

/// The bytes of the last frame of each story that do not fit (0: none), for the canvas.
pub fn overset_frames(d: &Document) -> Vec<NodeId> {
    d.layout.stories.iter().filter(|st| overset_bytes(d, &st.frames) > 0).filter_map(|st| st.frames.last().copied()).collect()
}

fn story_info(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let only = p.get("story").and_then(Value::as_u64);
    let stories: Vec<Value> = d
        .layout
        .stories
        .iter()
        .filter(|st| only.is_none_or(|o| o == u64::from(st.id)))
        .map(|st| {
            let over = overset_bytes(d, &st.frames);
            let pages: Vec<usize> = st.frames.iter().filter_map(|f| d.bounds_of(&[*f], false)).filter_map(|b| page_at(d, b).map(|i| i + 1)).collect();
            json!({
                "story": st.id, "name": st.name, "frames": st.frames.iter().map(|f| f.0).collect::<Vec<_>>(), "pages": pages,
                "chars": st.fragment.runs.iter().map(|r| r.text.chars().count()).sum::<usize>(),
                "overset": over > 0, "oversetBytes": over,
            })
        })
        .collect();
    Ok(json!({ "stories": stories }))
}

// ---------- frames ----------

fn frame_text(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.frame.text";
    let rect = rect_param(p, "rect", C)?;
    let text = str_param(p, "text").unwrap_or("").to_string();
    let name = str_param(p, "name").map(str::to_string);
    let (id, sid) = s.edit("Text Frame", |d, sel| {
        activate(d);
        let id = add_text_frame(d, rect, CharStyle::default(), &text)?;
        if let Some(n) = d.node_mut(id) {
            n.name = name.or(n.name.take());
        }
        let sid = d.layout.alloc_id();
        let nm = format!("Story {}", d.layout.stories.len() + 1);
        d.layout.stories.push(Story { id: sid, name: nm, fragment: Default::default(), frames: vec![id] });
        sel.set([id]);
        Ok((id, sid))
    })?;
    Ok(json!({ "id": id.0, "story": sid }))
}

fn frame_image(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.frame.image";
    let rect = rect_param(p, "rect", C)?;
    let name = str_param(p, "name").unwrap_or("Image frame").to_string();
    let id = s.edit("Image Frame", |d, sel| {
        activate(d);
        let id = d.alloc_id();
        let mut n = Node::new(id, NodeKind::Path { path: shapes::rectangle(rect), rule: Default::default(), live: None, clipping: false, guide: false });
        n.name = Some(name);
        n.appearance = Shared::new(Appearance::basic(Paint::None, solid([0x2d, 0x28, 0x25]), 0.75));
        let id = d.insert(d.default_layer(), usize::MAX, n)?;
        sel.set([id]);
        Ok(id)
    })?;
    Ok(json!({ "id": id.0 }))
}

/// The pieces of an image frame: the group, its clipping rectangle and its image (when it has one).
fn frame_parts(d: &Document, id: NodeId) -> Option<(NodeId, Rect, Option<NodeId>)> {
    let n = d.node(id)?;
    match &n.kind {
        NodeKind::Path { .. } => Some((id, d.bounds_of(&[id], false)?, None)),
        NodeKind::Group { children, clip: true } => {
            let clip = children.first()?;
            let img = children.iter().find(|c| matches!(c.kind, NodeKind::Image(_))).map(|c| c.id);
            Some((clip.id, d.bounds_of(&[clip.id], false)?, img))
        }
        _ => None,
    }
}

fn blob_of(p: &Value, c: &str) -> Result<Option<(String, ImageBlob, u32, u32)>> {
    let Some(b64) = str_param(p, "dataBase64") else { return Ok(None) };
    let bytes = brum_layout::base64::decode(b64).ok_or_else(|| bad(c, "`dataBase64` is not base64"))?;
    if bytes.len() > 64 << 20 {
        return Err(bad(c, "an image is at most 64 MB"));
    }
    let img = image::load_from_memory(&bytes).map_err(|e| bad(c, format!("the image could not be read: {e}")))?;
    let mime = if bytes.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else { "image/png" };
    let blob = ImageBlob::new(mime, bytes);
    let key = format!("lf-{}", blob.content_key());
    Ok(Some((key, blob, img.width(), img.height())))
}

fn fit_param(p: &Value, c: &str) -> Result<Fit> {
    match str_param(p, "fit") {
        None => Ok(Fit::Fill),
        Some(f) => Fit::from_id(f).ok_or_else(|| bad(c, "`fit` is fill, fit, stretch, center or frameToContent")),
    }
}

fn frame_place(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.frame.place";
    let id = checked_id(s, p.get("id").unwrap_or(&Value::Null), C)?;
    let fit = fit_param(p, C)?;
    let new = blob_of(p, C)?;
    let d0 = &s.doc()?.doc;
    let (clip_id, rect, old_img) = frame_parts(d0, id).ok_or_else(|| bad(C, "`id` must be an image frame (layout.frame.image)"))?;
    let loose = match p.get("imageId").filter(|v| !v.is_null()) {
        Some(v) => Some(checked_id(s, v, C)?),
        None => None,
    };
    let loose_key = match loose.map(|i| d0.node(i).map(|n| &n.kind)) {
        Some(Some(NodeKind::Image(im))) => Some(im.key.clone()),
        Some(_) => return Err(bad(C, "`imageId` must be a placed image")),
        None => None,
    };
    let (key, blob, w, h) = match new {
        Some(x) => x,
        None => {
            let key = loose_key.or_else(|| str_param(p, "key").map(str::to_string)).ok_or_else(|| bad(C, "give `dataBase64`, `key` or `imageId`"))?;
            let b = d0.images.get(&key).cloned().ok_or_else(|| bad(C, format!("no image `{key}` in the document")))?;
            let img = image::load_from_memory(&b.bytes).map_err(|e| bad(C, format!("the image could not be read: {e}")))?;
            (key, b, img.width(), img.height())
        }
    };
    let (xf, frame) = fit::place(rect, w, h, fit);
    let group = s.edit("Place Image in Frame", |d, sel| {
        d.images.insert(key.clone(), blob);
        if let Some(l) = loose {
            d.remove(l)?;
        }
        let im = ImageObject { key, width: w, height: h, xf, link: None, placement: Default::default(), pixels: None };
        let iid = d.alloc_id();
        let img_node = Node::new(iid, NodeKind::Image(Box::new(im)));
        let group = if let Some(old) = old_img {
            // The frame holds an image already: it is replaced.
            let (parent, at, _) = d.position(old).ok_or(EngineError::NoNode(old))?;
            d.remove(old)?;
            d.insert(parent, at, img_node)?;
            id
        } else {
            let (parent, at, _) = d.position(id).ok_or(EngineError::NoNode(id))?;
            let mut clip = (*d.remove(id)?).clone();
            if let NodeKind::Path { clipping, .. } = &mut clip.kind {
                *clipping = true;
            }
            let gid = d.alloc_id();
            let mut g = Node::new(gid, NodeKind::Group { children: vec![Arc::new(clip), Arc::new(img_node)], clip: true });
            g.name = Some("Image frame".to_string());
            d.insert(parent, at, g)?
        };
        if frame != rect
            && let Some(n) = d.node_mut(clip_id)
            && let NodeKind::Path { path, .. } = &mut n.kind
        {
            *path = shapes::rectangle(frame);
        }
        sel.set([group]);
        Ok(group)
    })?;
    Ok(json!({ "id": group.0, "width": w, "height": h }))
}

fn frame_fit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.frame.fit";
    let id = checked_id(s, p.get("id").unwrap_or(&Value::Null), C)?;
    let fit = fit_param(p, C)?;
    let d0 = &s.doc()?.doc;
    let (clip_id, rect, img) = frame_parts(d0, id).ok_or_else(|| bad(C, "`id` must be an image frame"))?;
    let img = img.ok_or_else(|| bad(C, "the frame has no image yet: layout.frame.place puts one in"))?;
    let (w, h) = match d0.node(img).map(|n| &n.kind) {
        Some(NodeKind::Image(i)) => (i.width, i.height),
        _ => return Err(bad(C, "the frame has no image")),
    };
    let (xf, frame) = fit::place(rect, w, h, fit);
    s.edit("Fit Image to Frame", |d, _| {
        if let Some(Node { kind: NodeKind::Image(i), .. }) = d.node_mut(img) {
            i.xf = xf;
        }
        if frame != rect
            && let Some(n) = d.node_mut(clip_id)
            && let NodeKind::Path { path, .. } = &mut n.kind
        {
            *path = shapes::rectangle(frame);
        }
        Ok(())
    })?;
    ok()
}

// ---------- styles ----------

fn style_base(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.style.setBase";
    let kind = match str_param(p, "kind") {
        Some("para") => "para",
        Some("char") => "char",
        _ => return Err(bad(C, "`kind` is para or char")),
    };
    let name = str_param(p, "name").ok_or_else(|| bad(C, "`name` is the style"))?.to_string();
    let base = match p.get("base") {
        Some(Value::Null) | None => None,
        Some(v) => Some(v.as_str().ok_or_else(|| bad(C, "`base` is a style name or null"))?.to_string()),
    };
    let d0 = &s.doc()?.doc;
    let defs = if kind == "para" { &d0.para_styles } else { &d0.char_styles };
    let normal = if kind == "para" { super::textstyles::NORMAL_PARA } else { super::textstyles::NORMAL_CHAR };
    let known = |n: &str| n == normal || defs.iter().any(|x| x.name == n);
    if !known(&name) || name == normal {
        return Err(bad(C, format!("no style `{name}` (the Normal style takes no base)")));
    }
    if let Some(b) = &base {
        if !known(b) {
            return Err(bad(C, format!("no style `{b}`")));
        }
        // A base may not lead back to the style itself.
        let mut cur = b.clone();
        for _ in 0..32 {
            if cur == name {
                return Err(bad(C, "a style cannot be based on itself, even through other styles"));
            }
            match d0.layout.style_bases.get(&format!("{kind}:{cur}")) {
                Some(n) => cur = n.clone(),
                None => break,
            }
        }
    }
    let key = format!("{kind}:{name}");
    let tk = if kind == "para" { super::textstyles::Kind::Para } else { super::textstyles::Kind::Char };
    s.edit("Base Style On", |d, _| {
        activate(d);
        // The style and the styles based on it apply something new: their text follows.
        let family = super::textstyles::family_before(d, tk, &name, true);
        match base {
            Some(b) => {
                d.layout.style_bases.insert(key, b);
            }
            None => {
                d.layout.style_bases.remove(&key);
            }
        }
        super::textstyles::family_after(d, tk, family)
    })?;
    ok()
}

// ---------- IDML ----------

fn idml_export(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.idml.export";
    let d = &s.doc()?.doc;
    let name = str_param(p, "name").unwrap_or("Brum document");
    let (bytes, warnings) = brum_layout::idml::write(d, name).map_err(|e| bad(C, e))?;
    match str_param(p, "path") {
        Some(path) => {
            super::fileio::write_file(path, &bytes)?;
            Ok(json!({ "path": path, "bytes": bytes.len(), "warnings": warnings }))
        }
        None => Ok(json!({ "dataBase64": craft_idml_b64(&bytes), "bytes": bytes.len(), "warnings": warnings })),
    }
}

fn idml_import(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.idml.import";
    let bytes = match (str_param(p, "path"), str_param(p, "dataBase64")) {
        (Some(path), _) => super::fileio::read_file(path)?,
        (None, Some(b)) => brum_layout::base64::decode(b).ok_or_else(|| bad(C, "`dataBase64` is not base64"))?,
        _ => return Err(bad(C, "give `path` or `dataBase64`")),
    };
    if !craft_idml_is(&bytes) {
        return Err(bad(C, "the file is not an IDML package"));
    }
    let imp = brum_layout::idml::read(&bytes).map_err(|e| bad(C, e))?;
    let d0 = &s.doc()?.doc;
    let blank = d0.artboards.len() == 1 && objects_on(d0, d0.artboards[0].rect).is_empty();
    let replace = p.get("replace").and_then(Value::as_bool).unwrap_or(blank);
    let before = d0.artboards.len();
    let mut warnings = imp.warnings.clone();
    s.begin_named_undo_group(Some("Import IDML".to_string()));
    let r = (|| -> Result<()> {
        if imp.facing || imp.first_number.is_some() {
            document_setup(s, &json!({ "facing": imp.facing, "startOn": if imp.start_left { "left" } else { "right" }, "firstNumber": imp.first_number.unwrap_or(1) }))?;
        }
        for (name, rgb) in imp.swatches.iter().take(2000) {
            let c = json!({ "model": "rgb", "r": f64::from(rgb[0]) / 255.0, "g": f64::from(rgb[1]) / 255.0, "b": f64::from(rgb[2]) / 255.0 });
            // A name the document has already keeps its own colour.
            let _ = s.execute("swatch.new", &json!({ "name": name, "color": c }));
        }
        for (kind, list) in [("para", &imp.para_styles), ("char", &imp.char_styles)] {
            for st in list.iter().take(2000) {
                let cmd = format!("{kind}Style.new");
                if s.execute(&cmd, &json!({ "name": st.name, "attrs": st.attrs })).is_err() {
                    // The style may be there already (named as the file names it); its attributes are set.
                    let set = format!("{kind}Style.setAttrs");
                    if s.execute(&set, &json!({ "name": st.name, "attrs": st.attrs })).is_err() {
                        warnings.push(format!("The {kind} style `{}` was not imported.", st.name));
                    }
                }
            }
            for st in list.iter() {
                if let Some(b) = &st.based_on
                    && s.execute("layout.style.setBase", &json!({ "kind": kind, "name": st.name, "base": b })).is_err()
                {
                    warnings.push(format!("The style `{}` was not based on `{b}`.", st.name));
                }
            }
        }
        // Masters first, so pages can take them.
        let mut master_ids: Vec<(String, u32)> = vec![];
        for m in &imp.masters {
            let id = master_new(s, &json!({ "name": m.name }))?;
            let id = id.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
            master_edit(s, &json!({ "id": id, "margins": m.margins, "columns": m.columns, "gutter": m.gutter, "items": m.items }))?;
            master_ids.push((m.id.clone(), id));
        }
        for (i, pg) in imp.pages.iter().enumerate() {
            page_add(s, &json!({ "width": pg.width, "height": pg.height, "master": null }))?;
            let n = before + i + 1;
            if let Some(mid) = pg.master.as_ref().and_then(|m| master_ids.iter().find(|x| x.0 == *m)).map(|x| x.1) {
                master_apply(s, &json!({ "page": n, "master": mid }))?;
            }
            page_setup(s, &json!({ "page": n, "margins": pg.margins, "columns": pg.columns, "gutter": pg.gutter, "hGuides": pg.h_guides, "vGuides": pg.v_guides }))?;
        }
        let origin = |s: &mut Session, page: usize| -> Result<(f64, f64)> {
            let a = s.doc()?.doc.artboards.get(before + page).map(|a| a.rect).ok_or_else(|| bad(C, "a page is missing"))?;
            Ok((a.x0, a.y0))
        };
        for st in &imp.stories {
            let mut rects = vec![];
            for f in &st.frames {
                let (ox, oy) = origin(s, f.page)?;
                rects.push([ox + f.rect[0], oy + f.rect[1], f.rect[2], f.rect[3]]);
            }
            let r = story_new(s, &json!({ "frames": rects, "text": st.text }))?;
            let sid = r.get("story").and_then(Value::as_u64).unwrap_or(0) as u32;
            story_rich(s, sid, &st.paras)?;
        }
        for sh in &imp.shapes {
            let (ox, oy) = origin(s, sh.page)?;
            shape_add(s, sh, ox, oy)?;
        }
        for pic in &imp.pictures {
            let (ox, oy) = origin(s, pic.page)?;
            let rect = [ox + pic.rect[0], oy + pic.rect[1], pic.rect[2], pic.rect[3]];
            let f = frame_image(s, &json!({ "rect": rect }))?;
            let data = match (&pic.embedded, &pic.link) {
                (Some(b), _) => Some(b.clone()),
                (None, Some(path)) => match super::fileio::read_file(path) {
                    Ok(b) => Some(b),
                    Err(_) => {
                        warnings.push(format!("The picture `{path}` is not on this computer: its frame is empty."));
                        None
                    }
                },
                _ => None,
            };
            if let (Some(bytes), Some(id)) = (data, f.get("id")) {
                let b64 = craft_idml_b64(&bytes);
                if frame_place(s, &json!({ "id": id, "dataBase64": b64, "fit": "fill" })).is_err() {
                    warnings.push("A picture could not be read (not a PNG or JPEG): its frame is empty.".to_string());
                }
            }
        }
        if replace && before == 1 {
            page_delete(s, &json!({ "page": 1 }))?;
            // The first page is at the origin again.
            s.edit("Place Pages", |d, _| {
                let dx = d.artboards.first().map_or(0.0, |a| -a.rect.x0);
                let members: Vec<Vec<NodeId>> = d.artboards.iter().map(|a| objects_on(d, a.rect)).collect();
                for m in &members {
                    shift(d, m, dx, 0.0);
                }
                for a in d.artboards.iter_mut() {
                    a.rect = Rect::new(a.rect.x0 + dx, a.rect.y0, a.rect.x1 + dx, a.rect.y1);
                }
                Ok(())
            })?;
            // The pages are named as a new document names them, from 1.
            s.edit("Name Pages", |d, _| {
                for (i, a) in d.artboards.iter_mut().enumerate() {
                    a.name = format!("Page {}", i + 1);
                }
                Ok(())
            })?;
        }
        Ok(())
    })();
    s.end_undo_group(r.is_err());
    r?;
    if imp.stories.iter().any(|st| st.text.contains(PAGE_NUMBER)) {
        warnings.push("Page number markers in the text were kept as the characters ‹#›; masters carry real page numbers (layout.master.addPageNumber).".to_string());
    }
    Ok(json!({
        "pages": imp.pages.len(), "stories": imp.stories.len(), "masters": imp.masters.len(), "shapes": imp.shapes.len(),
        "pictures": imp.pictures.len(), "paraStyles": imp.para_styles.len(), "charStyles": imp.char_styles.len(), "swatches": imp.swatches.len(),
        "warnings": warnings,
    }))
}

/// Gives a story its imported formatting: runs with their character attributes and paragraphs with theirs.
fn story_rich(s: &mut Session, sid: u32, paras: &[brum_layout::idml::ImportedPara]) -> Result<()> {
    use brum_doc::ParaStyle;
    let char_style = |name: &Option<String>, attrs: &serde_json::Map<String, Value>| -> CharStyle {
        let mut m = match serde_json::to_value(CharStyle::default()) {
            Ok(Value::Object(m)) => m,
            _ => Default::default(),
        };
        for (k, v) in attrs {
            m.insert(k.clone(), v.clone());
        }
        if let Some(n) = name {
            m.insert("style_name".into(), json!(n));
        }
        serde_json::from_value(Value::Object(m)).unwrap_or_default()
    };
    let para_style = |name: &Option<String>, attrs: &serde_json::Map<String, Value>| -> ParaStyle {
        let mut m = match serde_json::to_value(ParaStyle::default()) {
            Ok(Value::Object(m)) => m,
            _ => Default::default(),
        };
        for (k, v) in attrs {
            m.insert(k.clone(), v.clone());
        }
        if let Some(n) = name {
            m.insert("style_name".into(), json!(n));
        }
        serde_json::from_value(Value::Object(m)).unwrap_or_default()
    };
    let mut runs: Vec<TextRun> = vec![];
    let mut pstyles: Vec<ParaStyle> = vec![];
    for (i, pa) in paras.iter().enumerate() {
        pstyles.push(para_style(&pa.style, &pa.attrs));
        for r in &pa.runs {
            if !r.text.is_empty() {
                runs.push(TextRun::new(r.text.clone(), char_style(&r.style, &r.attrs)));
            }
        }
        if i + 1 < paras.len() {
            let st = runs.last().map(|r| r.style.clone()).unwrap_or_default();
            runs.push(TextRun::new("\n".to_string(), st));
        }
    }
    if runs.is_empty() {
        return Ok(());
    }
    s.edit("Format Story", |d, _| {
        let frames = d.layout.story(sid).map(|st| st.frames.clone()).unwrap_or_default();
        let live: Vec<NodeId> = frames.into_iter().filter(|id| text_of(d, *id).is_some()).collect();
        let Some(first) = live.first().copied() else { return Ok(()) };
        if let Some(NodeKind::Text(t)) = d.node_mut(first).map(|n| &mut n.kind) {
            t.runs = runs;
            t.ruby.clear();
            t.set_paragraph_styles(pstyles);
            refresh_bounds(t);
        }
        for id in &live {
            touch(d, *id);
        }
        Ok(())
    })?;
    Ok(())
}

fn gradient_paint(g: &brum_layout::idml::ImportedGradient) -> Paint {
    use brum_color::{Gradient, GradientKind, GradientPaint, GradientStop};
    let stops = g.stops.iter().map(|(offset, c)| GradientStop { offset: *offset, color: Color::rgb8(c[0], c[1], c[2]), opacity: 1.0, midpoint: 0.5, swatch: None, tint: 1.0, plates: None }).collect();
    let kind = if g.radial { GradientKind::Radial } else { GradientKind::Linear };
    let mut paint = GradientPaint::new(Gradient { kind, stops, dither: false, method: Default::default(), spread: Default::default(), repeats: 1 });
    paint.angle = g.angle;
    Paint::Gradient(Box::new(paint))
}

/// One imported shape on a page whose top left is `(ox, oy)`.
fn shape_add(s: &mut Session, sh: &brum_layout::idml::ImportedShape, ox: f64, oy: f64) -> Result<()> {
    use craft_geom::path::{Anchor, SubPath};
    use craft_geom::{PathData, Point};
    let subs: Vec<SubPath> = sh
        .subpaths
        .iter()
        .map(|(pts, closed)| {
            SubPath::new(
                pts.iter()
                    .map(|p| {
                        let t = |q: (f64, f64)| Point::new(q.0 + ox, q.1 + oy);
                        Anchor::with_handles(t(p[0]), t(p[1]), t(p[2]))
                    })
                    .collect(),
                *closed,
            )
        })
        .collect();
    if subs.is_empty() {
        return Ok(());
    }
    let name = match sh.kind.as_str() {
        "rectangle" => "Rectangle",
        "oval" => "Ellipse",
        "line" => "Line",
        _ => "Polygon",
    };
    s.edit("Add Shape", |d, _| {
        activate(d);
        let id = d.alloc_id();
        let mut n = Node::new(id, NodeKind::Path { path: PathData::new(subs), rule: Default::default(), live: None, clipping: false, guide: false });
        n.name = Some(name.to_string());
        let fill = sh.fill.map_or(Paint::None, solid);
        let stroke = sh.stroke.map_or(Paint::None, solid);
        let fill = sh.gradient.as_ref().map_or(fill, gradient_paint);
        let mut appearance = Appearance::basic(fill, stroke, sh.weight.max(0.0));
        if let Some(params) = &sh.shadow {
            appearance.effects.push(brum_doc::Effect { id: "stylize.dropShadow".to_string(), params: params.clone(), visible: true });
        }
        n.appearance = Shared::new(appearance);
        n.opacity = sh.opacity.clamp(0.0, 1.0) as f32;
        d.insert(d.default_layer(), usize::MAX, n)?;
        Ok(())
    })?;
    Ok(())
}

fn craft_idml_is(bytes: &[u8]) -> bool {
    brum_layout::idml::is_idml(bytes)
}

fn craft_idml_b64(bytes: &[u8]) -> String {
    brum_layout::idml::base64_encode(bytes)
}

// ---------- live masters ----------

fn master_set_item(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.setItem";
    let id = master_id(&s.doc()?.doc, p, C)?;
    let index = p.get("item").and_then(Value::as_u64).ok_or_else(|| bad(C, "`item` is the object's place in the master's list (layout.page.info lists the masters)"))? as usize;
    let rect = p.get("rect").map(|_| rect4(p, "rect", C)).transpose()?;
    let fill = p.get("fill").map(|v| rgb_of(v, C)).transpose()?;
    let color = p.get("color").map(|v| rgb_of(v, C)).transpose()?;
    let text = str_param(p, "text").map(str::to_string);
    let size = p.get("size").and_then(Value::as_f64).filter(|v| *v > 0.0 && *v <= 1296.0);
    let align = match str_param(p, "align") {
        None => None,
        Some("left") => Some(MasterAlign::Left),
        Some("center") => Some(MasterAlign::Center),
        Some("right") => Some(MasterAlign::Right),
        Some(_) => return Err(bad(C, "`align` is left, center or right")),
    };
    if s.doc()?.doc.layout.master(id).is_none_or(|m| index >= m.items.len()) {
        return Err(bad(C, format!("the master has no object {index}")));
    }
    s.edit("Edit Master Object", |d, _| {
        if let Some(m) = d.layout.masters.iter_mut().find(|m| m.id == id)
            && let Some(item) = m.items.get_mut(index)
        {
            match item {
                MasterItem::Rect { rect: r, fill: f } => {
                    if let Some(v) = rect {
                        *r = v;
                    }
                    if let Some(v) = fill {
                        *f = v;
                    }
                }
                MasterItem::Text { rect: r, text: t, size: sz, color: c, align: a } => {
                    if let Some(v) = rect {
                        *r = v;
                    }
                    if let Some(v) = &text {
                        *t = v.clone();
                    }
                    if let Some(v) = size {
                        *sz = v;
                    }
                    if let Some(v) = color {
                        *c = v;
                    }
                    if let Some(v) = align {
                        *a = v;
                    }
                }
            }
        }
        rebuild_masters(d)
    })?;
    ok()
}

fn rect4(p: &Value, key: &str, c: &str) -> Result<[f64; 4]> {
    let a = p.get(key).and_then(Value::as_array).filter(|a| a.len() == 4).ok_or_else(|| bad(c, format!("`{key}` must be [x, y, width, height]")))?;
    let n: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite()).collect();
    if n.len() != 4 || n[2] <= 0.0 || n[3] <= 0.0 {
        return Err(bad(c, format!("`{key}` must be four finite numbers with a positive width and height")));
    }
    Ok([n[0], n[1], n[2], n[3]])
}

fn rgb_of(v: &Value, c: &str) -> Result<[u8; 3]> {
    let a = v.as_array().filter(|a| a.len() == 3).ok_or_else(|| bad(c, "a colour is [r, g, b]"))?;
    let mut o = [0u8; 3];
    for (i, x) in a.iter().enumerate() {
        o[i] = x.as_u64().filter(|n| *n <= 255).ok_or_else(|| bad(c, "colour values are 0 to 255"))? as u8;
    }
    Ok(o)
}

fn master_item_range(d: &Document, page: usize, p: &Value, c: &str) -> Result<(u32, Vec<usize>)> {
    let ab = d.artboards[page].id;
    let setup = d.layout.page(ab).ok_or_else(|| bad(c, "the page has no master"))?;
    let m = setup.master.and_then(|m| d.layout.master(m)).ok_or_else(|| bad(c, "the page has no master"))?;
    let items: Vec<usize> = match p.get("item").and_then(Value::as_u64) {
        Some(i) if (i as usize) < m.items.len() => vec![i as usize],
        Some(i) => return Err(bad(c, format!("the master has no object {i}"))),
        None => (0..m.items.len()).collect(),
    };
    Ok((ab, items))
}

fn master_override(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.override";
    let d0 = &s.doc()?.doc;
    let page = page_param(d0, p.get("page").and_then(Value::as_u64).unwrap_or(0), C)?;
    let (ab, items) = master_item_range(d0, page, p, C)?;
    let rect = d0.artboards[page].rect;
    s.edit("Override Master Object", |d, sel| {
        let mid = d.layout.page(ab).and_then(|pg| pg.master).unwrap_or(0);
        let master_items: Vec<MasterItem> = d.layout.master(mid).map(|m| m.items.clone()).unwrap_or_default();
        let mut made = vec![];
        for k in items {
            if d.layout.page(ab).is_some_and(|pg| pg.overrides.contains(&k)) {
                continue;
            }
            let mut n = master_node(d, &master_items[k], rect, d.layout.page_number(page));
            n.locked = false;
            n.name = Some("Master object (this page)".to_string());
            made.push(d.insert(d.default_layer(), usize::MAX, n)?);
            d.layout.page_mut(ab).overrides.push(k);
        }
        rebuild_masters(d)?;
        sel.set(made);
        Ok(())
    })?;
    ok()
}

fn master_restore(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.master.restore";
    let d0 = &s.doc()?.doc;
    let page = page_param(d0, p.get("page").and_then(Value::as_u64).unwrap_or(0), C)?;
    let (ab, items) = master_item_range(d0, page, p, C)?;
    s.edit("Restore Master Object", |d, _| {
        // The page's own copies are the objects named so on that page.
        let rect = d.artboards[page].rect;
        let own: Vec<NodeId> = objects_on(d, rect)
            .into_iter()
            .filter(|id| d.node(*id).is_some_and(|n| n.name.as_deref() == Some("Master object (this page)")))
            .collect();
        let overridden: Vec<usize> = d.layout.page(ab).map(|pg| pg.overrides.clone()).unwrap_or_default();
        let back: Vec<usize> = items.iter().copied().filter(|k| overridden.contains(k)).collect();
        // One copy for each override, in the order they were made.
        for (n, k) in overridden.iter().enumerate() {
            if back.contains(k)
                && let Some(id) = own.get(n)
            {
                let _ = d.remove(*id);
            }
        }
        d.layout.page_mut(ab).overrides.retain(|k| !back.contains(k));
        rebuild_masters(d)
    })?;
    ok()
}

fn document_setup(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "layout.document.setup";
    let facing = p.get("facing").map(|v| v.as_bool().ok_or_else(|| bad(C, "`facing` is true or false"))).transpose()?;
    let start_left = match str_param(p, "startOn") {
        None => None,
        Some("left") => Some(true),
        Some("right") => Some(false),
        Some(_) => return Err(bad(C, "`startOn` is left or right")),
    };
    let first = p.get("firstNumber").map(|v| v.as_u64().filter(|n| (1..=100_000).contains(n)).ok_or_else(|| bad(C, "`firstNumber` is 1 to 100000"))).transpose()?;
    s.edit("Document Setup", |d, _| {
        activate(d);
        let mut l: Layout = (*d.layout).clone();
        if let Some(f) = facing {
            l.facing = f;
        }
        if let Some(v) = start_left {
            l.start_left = v;
        }
        if let Some(n) = first {
            l.first_number = if n == 1 { 0 } else { n as u32 };
        }
        *d.layout = l;
        relayout(d);
        rebuild_masters(d)
    })?;
    ok()
}
