//! IDML read and write for what the Layout studio holds: pages and spreads (facing pages), margins, columns and
//! guides; master pages with their page numbers; stories with paragraph and character formatting and the styles
//! they use (based-on kept); colours; rectangles, ovals, lines and polygons; and placed pictures (embedded or
//! linked). Read from the open IDML specification (`docs/idml-spec.md`); not opened in any other product.
//! What is left out is named in `warnings`.

use std::collections::{BTreeMap, BTreeSet};

use craft_idml::value::{base64_decode, base64_encode as b64, matrix, nums, num, point, point_str, uid, uri_to_path};
use craft_idml::{El, Node, Package, designmap_include, designmap_root, designmap_xml, part_root, part_xml, with_props, prop, write_package};
use serde_json::{Map, Value, json};

use brum_color::{Color, Paint};
use brum_doc::layout::{MasterAlign, MasterItem, PAGE_NUMBER};
use brum_doc::{Document, NodeId, NodeKind, TextKind};
use craft_geom::path::{Anchor, SubPath};
use craft_geom::Point;

type Attrs = Map<String, Value>;

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedFrame {
    pub page: usize,
    /// x, y, width, height from the page's top left corner.
    pub rect: [f64; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedRun {
    pub text: String,
    pub style: Option<String>,
    pub attrs: Attrs,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedPara {
    pub style: Option<String>,
    pub attrs: Attrs,
    pub runs: Vec<ImportedRun>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedStory {
    pub text: String,
    pub paras: Vec<ImportedPara>,
    /// In flow order.
    pub frames: Vec<ImportedFrame>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedStyle {
    pub name: String,
    pub based_on: Option<String>,
    pub attrs: Attrs,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedShape {
    pub page: usize,
    /// "rectangle", "oval", "line" or "polygon".
    pub kind: String,
    /// Subpaths of (anchor, in handle, out handle) from the page's top left, and whether each is closed.
    pub subpaths: Vec<(Vec<[(f64, f64); 3]>, bool)>,
    pub fill: Option<[u8; 3]>,
    pub stroke: Option<[u8; 3]>,
    pub weight: f64,
    /// The gradient that fills it, in place of `fill`.
    pub gradient: Option<ImportedGradient>,
    /// 0..1.
    pub opacity: f64,
    /// The drop shadow's effect parameters.
    pub shadow: Option<Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedGradient {
    pub radial: bool,
    /// Where (0..1) and which colour.
    pub stops: Vec<(f32, [u8; 3])>,
    /// Degrees, counterclockwise.
    pub angle: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedPicture {
    pub page: usize,
    pub rect: [f64; 4],
    pub embedded: Option<Vec<u8>>,
    /// The file a linked picture names.
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedMaster {
    pub id: String,
    pub name: String,
    pub margins: [f64; 4],
    pub columns: u32,
    pub gutter: f64,
    pub items: Vec<MasterItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedPage {
    pub width: f64,
    pub height: f64,
    /// Top, left, bottom, right.
    pub margins: [f64; 4],
    pub columns: u32,
    pub gutter: f64,
    pub h_guides: Vec<f64>,
    pub v_guides: Vec<f64>,
    /// The master's id in the package.
    pub master: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    pub pages: Vec<ImportedPage>,
    pub stories: Vec<ImportedStory>,
    pub masters: Vec<ImportedMaster>,
    pub para_styles: Vec<ImportedStyle>,
    pub char_styles: Vec<ImportedStyle>,
    /// Named colours: name and RGB.
    pub swatches: Vec<(String, [u8; 3])>,
    pub shapes: Vec<ImportedShape>,
    pub pictures: Vec<ImportedPicture>,
    pub facing: bool,
    pub start_left: bool,
    /// The number the first page has, when it is not 1.
    pub first_number: Option<u32>,
    pub warnings: Vec<String>,
}

/// Whether `bytes` look like an IDML package.
pub fn is_idml(bytes: &[u8]) -> bool {
    craft_idml::is_idml(bytes)
}

/// `bytes` as base64 text.
pub fn base64_encode(bytes: &[u8]) -> String {
    b64(bytes)
}

// ---------- shared helpers ----------

const IDENT: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    // `b` first, then `a`.
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn apply(m: [f64; 6], (x, y): (f64, f64)) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn tf(e: &El) -> [f64; 6] {
    e.attr("ItemTransform").and_then(matrix).unwrap_or(IDENT)
}

/// An IDML property, as an attribute or as a child of `<Properties>`.
fn prop_of(e: &El, key: &str) -> Option<String> {
    if let Some(v) = e.attr(key) {
        return Some(v.to_string());
    }
    e.child("Properties").and_then(|p| p.child(key)).map(|c| c.text().trim().to_string()).filter(|s| !s.is_empty())
}

fn rgb_of_paint(p: &Paint) -> Option<[u8; 3]> {
    match p {
        Paint::Solid { color, .. } => {
            let c = color.to_rgb();
            Some([(c[0].clamp(0.0, 1.0) * 255.0).round() as u8, (c[1].clamp(0.0, 1.0) * 255.0).round() as u8, (c[2].clamp(0.0, 1.0) * 255.0).round() as u8])
        }
        _ => None,
    }
}

fn paint_json(rgb: [u8; 3]) -> Value {
    json!({ "type": "solid", "color": { "model": "rgb", "r": f64::from(rgb[0]) / 255.0, "g": f64::from(rgb[1]) / 255.0, "b": f64::from(rgb[2]) / 255.0 } })
}

fn rgb_of_json(v: &Value) -> Option<[u8; 3]> {
    let c = v.get("color")?;
    let g = |k: &str| c.get(k).and_then(Value::as_f64).map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
    Some([g("r")?, g("g")?, g("b")?])
}

fn color_self(rgb: [u8; 3]) -> String {
    format!("Color/r{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn short_style(kind: &str, s: &str) -> Option<String> {
    // "ParagraphStyle/Group%3aName", "ParagraphStyle/$ID/[No paragraph style]", "n".
    let rest = s.strip_prefix(&format!("{kind}/"))?;
    let rest = rest.rsplit('/').next().unwrap_or(rest);
    let name = craft_idml::value::unescape_id(rest.rsplit(':').next().unwrap_or(rest));
    (!name.starts_with('[') && !name.is_empty()).then_some(name)
}

const JUSTIFY: [(&str, &str); 8] = [
    ("Left", "LeftAlign"),
    ("Center", "CenterAlign"),
    ("Right", "RightAlign"),
    ("JustifyLeft", "LeftJustified"),
    ("JustifyCenter", "CenterJustified"),
    ("JustifyRight", "RightJustified"),
    ("JustifyAll", "FullyJustified"),
    ("Auto", "ToBindingSide"),
];

// ---------- read ----------

fn cmyk_rgb(c: f64, m: f64, y: f64, k: f64) -> [u8; 3] {
    let f = |v: f64| (255.0 * (1.0 - (v / 100.0).clamp(0.0, 1.0)) * (1.0 - (k / 100.0).clamp(0.0, 1.0))).round() as u8;
    [f(c), f(m), f(y)]
}

fn swatch_rgb(e: &El) -> Option<[u8; 3]> {
    let v = nums(e.attr("ColorValue")?);
    match (e.attr("Space")?, v.as_slice()) {
        ("RGB", [r, g, b]) => Some([r.round().clamp(0.0, 255.0) as u8, g.round().clamp(0.0, 255.0) as u8, b.round().clamp(0.0, 255.0) as u8]),
        ("CMYK", [c, m, y, k]) => Some(cmyk_rgb(*c, *m, *y, *k)),
        ("LAB", _) | _ => None,
    }
}

/// The character attributes an element sets, as Brum style attributes.
fn char_attrs_of(e: &El, sw: &BTreeMap<String, [u8; 3]>) -> Attrs {
    let mut m = Attrs::new();
    if let Some(f) = prop_of(e, "AppliedFont") {
        m.insert("font_family".into(), json!(f));
    }
    if let Some(f) = e.attr("FontStyle") {
        m.insert("font_style".into(), json!(f));
    }
    if let Some(v) = e.attr_f64("PointSize") {
        m.insert("size".into(), json!(v));
    }
    if let Some(v) = prop_of(e, "Leading").and_then(|v| v.parse::<f64>().ok()) {
        m.insert("leading".into(), json!(v));
    }
    if let Some(v) = e.attr_f64("Tracking") {
        m.insert("tracking".into(), json!(v));
    }
    if let Some(rgb) = e.attr("FillColor").and_then(|c| sw.get(c)) {
        m.insert("fill".into(), paint_json(*rgb));
    }
    if let Some(v) = e.attr_bool("Underline") {
        m.insert("underline".into(), json!(v));
    }
    if let Some(v) = e.attr_bool("StrikeThru") {
        m.insert("strikethrough".into(), json!(v));
    }
    if let Some(c) = e.attr("Capitalization") {
        m.insert("all_caps".into(), json!(c == "AllCaps"));
    }
    m
}

fn para_attrs_of(e: &El) -> Attrs {
    let mut m = Attrs::new();
    if let Some(j) = e.attr("Justification")
        && let Some((b, _)) = JUSTIFY.iter().find(|(_, i)| *i == j)
    {
        m.insert("justify".into(), json!(b));
    }
    for (k, key) in [("LeftIndent", "left_indent"), ("RightIndent", "right_indent"), ("FirstLineIndent", "first_line_indent"), ("SpaceBefore", "space_before"), ("SpaceAfter", "space_after")] {
        if let Some(v) = e.attr_f64(k) {
            m.insert(key.into(), json!(v));
        }
    }
    if let Some(v) = e.attr_bool("Hyphenation") {
        m.insert("hyphenate".into(), json!(v));
    }
    if let Some(list) = e.child("Properties").and_then(|p| p.child("TabList")) {
        let mut tabs: Vec<(f64, Value)> = list
            .find_all("ListItem")
            .filter_map(|item| {
                let text = |k: &str| item.child(k).map(|c| c.text().into_owned());
                let position = text("Position")?.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
                let align = text("Alignment").unwrap_or_default();
                let align = TABS.iter().find(|(_, i)| *i == align.trim()).map_or("left", |(b, _)| *b);
                let leader: String = text("Leader").unwrap_or_default().chars().take(8).collect();
                let on = text("AlignmentCharacter").and_then(|c| c.chars().next()).unwrap_or('.');
                Some((position, json!({ "position": position, "align": align, "leader": leader, "alignOn": on })))
            })
            .take(64)
            .collect();
        tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
        m.insert("tabs".into(), Value::Array(tabs.into_iter().map(|t| t.1).collect()));
    }
    m
}

fn is_para_key(key: &str) -> bool {
    matches!(key, "justify" | "left_indent" | "right_indent" | "first_line_indent" | "space_before" | "space_after" | "hyphenate" | "tabs")
}

const TABS: [(&str, &str); 4] = [("left", "LeftAlign"), ("center", "CenterAlign"), ("right", "RightAlign"), ("decimal", "CharacterAlign")];

fn read_styles(top: &[El], sw: &BTreeMap<String, [u8; 3]>, out: &mut Imported) {
    for t in top {
        for (root, tag, prefix, para) in [("RootParagraphStyleGroup", "ParagraphStyle", "ParagraphStyle", true), ("RootCharacterStyleGroup", "CharacterStyle", "CharacterStyle", false)] {
            if t.local() != root {
                continue;
            }
            for st in t.find_all(tag) {
                let Some(name) = st.attr("Self").and_then(|s| short_style(prefix, s)) else { continue };
                let based_on = prop_of(st, "BasedOn").and_then(|b| short_style(prefix, &b)).filter(|b| *b != name);
                let attrs = if para {
                    let mut a = para_attrs_of(st);
                    a.extend(char_attrs_of(st, sw));
                    a
                } else {
                    char_attrs_of(st, sw)
                };
                let s = ImportedStyle { name, based_on, attrs };
                if para { out.para_styles.push(s) } else { out.char_styles.push(s) }
            }
        }
    }
}

fn story_paras(story: &El, sw: &BTreeMap<String, [u8; 3]>, specials: &mut usize) -> Vec<ImportedPara> {
    let mut paras: Vec<ImportedPara> = vec![];
    let mut cur = ImportedPara::default();
    fn walk(e: &El, sw: &BTreeMap<String, [u8; 3]>, cur: &mut ImportedPara, paras: &mut Vec<ImportedPara>, cs: &(Option<String>, Attrs), specials: &mut usize, notes: &mut Vec<Vec<ImportedPara>>) {
        for n in &e.children {
            match n {
                Node::El(c) => match c.local() {
                    "Properties" => {}
                    // Kept as text: the note's number here, its words at the end of the story.
                    "Footnote" => {
                        let mut inner = vec![];
                        let mut first = ImportedPara::default();
                        walk(c, sw, &mut first, &mut inner, &(None, Attrs::new()), specials, notes);
                        inner.push(first);
                        notes.push(inner);
                        cur.runs.push(ImportedRun { text: format!("[{}]", notes.len()), style: cs.0.clone(), attrs: cs.1.clone() });
                    }
                    // Brum has no tables: one paragraph for each row, with a tab between cells.
                    "Table" => {
                        let mut rows: BTreeMap<u32, BTreeMap<u32, String>> = BTreeMap::new();
                        for cell in c.children("Cell") {
                            let Some((column, row)) = cell.attr("Name").and_then(|n| n.split_once(':')) else { continue };
                            let (Ok(column), Ok(row)) = (column.parse::<u32>(), row.parse::<u32>()) else { continue };
                            let mut inner = vec![];
                            let mut first = ImportedPara::default();
                            walk(cell, sw, &mut first, &mut inner, &(None, Attrs::new()), specials, notes);
                            inner.push(first);
                            rows.entry(row).or_default().insert(column, plain(&inner).replace('\n', " "));
                        }
                        for cells in rows.into_values() {
                            if !cur.runs.is_empty() {
                                let next = ImportedPara { style: cur.style.clone(), attrs: cur.attrs.clone(), runs: vec![] };
                                paras.push(std::mem::replace(cur, next));
                            }
                            let text = cells.into_values().collect::<Vec<_>>().join("\t");
                            cur.runs.push(ImportedRun { text, style: cs.0.clone(), attrs: cs.1.clone() });
                        }
                    }
                    "ParagraphStyleRange" => {
                        if cur.runs.is_empty() {
                            cur.style = c.attr("AppliedParagraphStyle").and_then(|s| short_style("ParagraphStyle", s));
                            cur.attrs = para_attrs_of(c);
                        }
                        walk(c, sw, cur, paras, cs, specials, notes);
                    }
                    "CharacterStyleRange" => {
                        let s = (c.attr("AppliedCharacterStyle").and_then(|s| short_style("CharacterStyle", s)), char_attrs_of(c, sw));
                        walk(c, sw, cur, paras, &s, specials, notes);
                    }
                    "Content" => cur.runs.push(ImportedRun { text: c.text().into_owned(), style: cs.0.clone(), attrs: cs.1.clone() }),
                    "Br" => {
                        let next = ImportedPara { style: cur.style.clone(), attrs: cur.attrs.clone(), runs: vec![] };
                        paras.push(std::mem::replace(cur, next));
                    }
                    _ => walk(c, sw, cur, paras, cs, specials, notes),
                },
                Node::Pi { target, data } if target == "ACE" => {
                    if data.trim() == "18" {
                        cur.runs.push(ImportedRun { text: PAGE_NUMBER.to_string(), style: cs.0.clone(), attrs: cs.1.clone() });
                    } else {
                        *specials += 1;
                    }
                }
                _ => {}
            }
        }
    }
    let mut notes = vec![];
    walk(story, sw, &mut cur, &mut paras, &(None, Attrs::new()), specials, &mut notes);
    paras.push(cur);
    for (i, mut note) in notes.into_iter().enumerate() {
        if let Some(run) = note.first_mut().and_then(|p| p.runs.first_mut()) {
            run.text = format!("[{}] {}", i + 1, run.text.trim_start());
        }
        paras.extend(note);
    }
    paras
}

fn plain(paras: &[ImportedPara]) -> String {
    paras.iter().map(|p| p.runs.iter().map(|r| r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// Every page item under `e` with the transform of the groups around it.
fn page_items<'a>(e: &'a El, m: [f64; 6], depth: usize, out: &mut Vec<(&'a El, [f64; 6])>) {
    if depth > 64 {
        return;
    }
    for n in &e.children {
        let Node::El(c) = n else { continue };
        if matches!(c.local(), "TextFrame" | "Rectangle" | "Oval" | "Polygon" | "GraphicLine") {
            out.push((c, m));
        }
        let inside = if c.local() == "Group" { mul(m, tf(c)) } else { m };
        page_items(c, inside, depth + 1, out);
    }
}

fn moved(sub: Vec<(Vec<[(f64, f64); 3]>, bool)>, m: [f64; 6]) -> Vec<(Vec<[(f64, f64); 3]>, bool)> {
    sub.into_iter().map(|(pts, closed)| (pts.into_iter().map(|p| [apply(m, p[0]), apply(m, p[1]), apply(m, p[2])]).collect(), closed)).collect()
}

/// The gradients the package names, by their ids.
fn gradients(top: &[El], sw: &BTreeMap<String, [u8; 3]>) -> BTreeMap<String, ImportedGradient> {
    let mut out = BTreeMap::new();
    for t in top {
        for g in (t.local() == "Gradient").then_some(t).into_iter().chain(t.find_all("Gradient")) {
            let Some(id) = g.attr("Self") else { continue };
            let stops: Vec<(f32, [u8; 3])> = g
                .find_all("GradientStop")
                .filter_map(|s| {
                    let at = (s.attr_f64("Location").unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32;
                    Some((at, *sw.get(s.attr("StopColor")?)?))
                })
                .take(64)
                .collect();
            if stops.len() >= 2 {
                out.insert(id.to_string(), ImportedGradient { radial: g.attr("Type") == Some("Radial"), stops, angle: 0.0 });
            }
        }
    }
    out
}

/// An item's opacity (0..1) and drop shadow.
fn transparency(item: &El, sw: &BTreeMap<String, [u8; 3]>) -> (f64, Option<Value>) {
    let Some(set) = item.child("TransparencySetting") else { return (1.0, None) };
    let opacity = set.child("BlendingSetting").and_then(|b| b.attr_f64("Opacity")).filter(|v| v.is_finite()).map_or(1.0, |v| (v / 100.0).clamp(0.0, 1.0));
    let shadow = set.child("DropShadowSetting").filter(|d| d.attr("Mode") == Some("Drop")).map(|d| {
        let n = |k: &str, or: f64| d.attr_f64(k).filter(|v| v.is_finite()).unwrap_or(or);
        let c = d.attr("EffectColor").and_then(|c| sw.get(c)).copied().unwrap_or([0, 0, 0]);
        let mode = d.attr("BlendMode").unwrap_or("Multiply");
        let mode = mode.chars().next().map(|f| f.to_ascii_lowercase().to_string() + mode.get(f.len_utf8()..).unwrap_or("")).unwrap_or_default();
        json!({ "mode": mode, "opacity": n("Opacity", 75.0), "x": n("XOffset", 7.0), "y": n("YOffset", 7.0), "blur": n("Size", 5.0), "color": format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) })
    });
    (opacity, shadow)
}

fn shape_points(item: &El) -> Vec<(Vec<[(f64, f64); 3]>, bool)> {
    let m = tf(item);
    let mut out = vec![];
    for g in item.find_all("GeometryPathType") {
        let mut pts = vec![];
        for p in g.find_all("PathPointType") {
            let Some(a) = p.attr("Anchor").and_then(point) else { continue };
            let l = p.attr("LeftDirection").and_then(point).unwrap_or(a);
            let r = p.attr("RightDirection").and_then(point).unwrap_or(a);
            pts.push([apply(m, a), apply(m, l), apply(m, r)]);
        }
        if pts.len() >= 2 {
            out.push((pts, g.attr_bool("PathOpen") != Some(true)));
        }
    }
    out
}

fn bounds_pts(sub: &[(Vec<[(f64, f64); 3]>, bool)]) -> Option<[f64; 4]> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (pts, _) in sub {
        for p in pts {
            x0 = x0.min(p[0].0);
            y0 = y0.min(p[0].1);
            x1 = x1.max(p[0].0);
            y1 = y1.max(p[0].1);
        }
    }
    (x0.is_finite() && x1 >= x0 && y1 >= y0).then_some([x0, y0, x1, y1])
}

struct PageAt {
    r: [f64; 4],
    origin: (f64, f64),
    index: usize,
}

/// Reads the pages, masters, stories, styles and art of an IDML package.
pub fn read(bytes: &[u8]) -> Result<Imported, String> {
    let mut pkg = Package::open(bytes).map_err(|e| e.to_string())?;
    let doc = pkg.document().map_err(|e| e.to_string())?;
    let mut out = Imported { warnings: doc.warnings.clone(), ..Default::default() };
    let mut sw: BTreeMap<String, [u8; 3]> = BTreeMap::new();
    for t in &doc.top {
        let own = (t.local() == "Color").then_some(t);
        for c in own.into_iter().chain(t.find_all("Color")) {
            if let (Some(s), Some(rgb)) = (c.attr("Self"), swatch_rgb(c)) {
                sw.insert(s.to_string(), rgb);
                let auto = |n: &str| n.len() == 7 && n.starts_with('r') && n[1..].chars().all(|c| c.is_ascii_hexdigit());
                if let Some(n) = c.attr("Name").filter(|n| !auto(n)) {
                    out.swatches.push((n.to_string(), rgb));
                }
            }
        }
    }
    read_styles(&doc.top, &sw, &mut out);
    let grads = gradients(&doc.top, &sw);
    // Stories first, so frames and masters can use their text.
    let mut specials = 0;
    let (mut tables, mut footnotes) = (0, 0);
    let mut story_paras_by_id: BTreeMap<String, Vec<ImportedPara>> = BTreeMap::new();
    for t in &doc.top {
        if t.local() == "Story" {
            tables += t.find_all("Table").count();
            footnotes += t.find_all("Footnote").count();
            story_paras_by_id.insert(t.attr("Self").unwrap_or("").to_string(), story_paras(t, &sw, &mut specials));
        }
    }
    struct Fr {
        story: String,
        id: String,
        prev: String,
        next: String,
        frame: ImportedFrame,
        order: usize,
    }
    let mut frs: Vec<Fr> = vec![];
    let (mut off_page, mut links_lost, mut two_page_masters) = (0, 0, 0);
    let none = |s: Option<&str>| s.filter(|v| *v != "n").unwrap_or("").to_string();
    let rgb_attr = |e: &El, k: &str| e.attr(k).and_then(|c| sw.get(c)).copied();
    for top in &doc.top {
        match top.local() {
            "MasterSpread" => {
                let Some(p) = top.child("Page") else { continue };
                let g = |k: &str, d: f64| p.child("MarginPreference").and_then(|m| m.attr_f64(k)).filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(d);
                let b = p.attr("GeometricBounds").map(nums).unwrap_or_default();
                let (w, h, l0, t0) = match b.as_slice() {
                    [t, l, bo, r] => (r - l, bo - t, *l, *t),
                    _ => (612.0, 792.0, 0.0, 0.0),
                };
                let pm = tf(p);
                let origin = (pm[4] + l0, pm[5] + t0);
                if top.children("Page").count() > 1 {
                    two_page_masters += 1;
                }
                let mut items = vec![];
                let mut found = vec![];
                page_items(top, IDENT, 0, &mut found);
                for (item, gm) in found {
                    match item.local() {
                        "Rectangle" | "Oval" | "Polygon" => {
                            let (Some(fill), Some(b)) = (rgb_attr(item, "FillColor"), bounds_pts(&moved(shape_points(item), gm))) else { continue };
                            items.push(MasterItem::Rect { rect: [b[0] - origin.0, b[1] - origin.1, b[2] - b[0], b[3] - b[1]], fill });
                        }
                        "TextFrame" => {
                            let Some(b) = bounds_pts(&moved(shape_points(item), gm)) else { continue };
                            let paras = story_paras_by_id.get(item.attr("ParentStory").unwrap_or("")).cloned().unwrap_or_default();
                            let first = paras.iter().flat_map(|p| p.runs.iter()).next();
                            let size = first.and_then(|r| r.attrs.get("size")).and_then(Value::as_f64).unwrap_or(10.0);
                            let color = first.and_then(|r| r.attrs.get("fill")).and_then(rgb_of_json).unwrap_or([0, 0, 0]);
                            let just = paras.first().and_then(|p| p.attrs.get("justify")).and_then(Value::as_str).unwrap_or("Left");
                            let align = match just {
                                "Center" | "JustifyCenter" => MasterAlign::Center,
                                "Right" | "JustifyRight" => MasterAlign::Right,
                                _ => MasterAlign::Left,
                            };
                            items.push(MasterItem::Text { rect: [b[0] - origin.0, b[1] - origin.1, b[2] - b[0], b[3] - b[1]], text: plain(&paras), size, color, align });
                        }
                        _ => {}
                    }
                }
                out.masters.push(ImportedMaster {
                    id: top.attr("Self").unwrap_or("").to_string(),
                    name: top.attr("Name").unwrap_or("Master").to_string(),
                    margins: [g("Top", 36.0), g("Left", 36.0), g("Bottom", 36.0), g("Right", 36.0)],
                    columns: p.child("MarginPreference").and_then(|m| m.attr_u32("ColumnCount")).unwrap_or(1).clamp(1, 24),
                    gutter: g("ColumnGutter", 12.0),
                    items: if w > 0.0 && h > 0.0 { items } else { vec![] },
                });
            }
            "Spread" => {
                let mut pages_here: Vec<PageAt> = vec![];
                let page_count = top.children("Page").count();
                if page_count >= 2 {
                    if out.pages.is_empty() {
                        out.start_left = true;
                    }
                    out.facing = true;
                }
                for p in top.children("Page") {
                    let b = p.attr("GeometricBounds").map(nums).unwrap_or_default();
                    let [t, l, bo, r] = match b.as_slice() {
                        [a, b, c, d] => [*a, *b, *c, *d],
                        _ => continue,
                    };
                    let m = tf(p);
                    let (w, h) = (r - l, bo - t);
                    if !(w >= 1.0 && h >= 1.0 && w <= 14_400.0 && h <= 14_400.0) {
                        out.warnings.push("A page with a size outside 1 to 14400 points was left out.".to_string());
                        continue;
                    }
                    let mp = p.child("MarginPreference");
                    let g = |k: &str, d: f64| mp.and_then(|m| m.attr_f64(k)).filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(d);
                    let index = out.pages.len();
                    if index == 0 {
                        out.first_number = p.attr("Name").and_then(|n| n.trim().parse::<u32>().ok()).filter(|n| (1..=100_000).contains(n));
                    }
                    out.pages.push(ImportedPage {
                        width: w,
                        height: h,
                        margins: [g("Top", 36.0), g("Left", 36.0), g("Bottom", 36.0), g("Right", 36.0)],
                        columns: mp.and_then(|m| m.attr_u32("ColumnCount")).unwrap_or(1).clamp(1, 24),
                        gutter: g("ColumnGutter", 12.0),
                        h_guides: vec![],
                        v_guides: vec![],
                        master: p.attr("AppliedMaster").filter(|v| *v != "n").map(str::to_string),
                    });
                    pages_here.push(PageAt { r: [m[4] + l, m[5] + t, m[4] + r, m[5] + bo], origin: (m[4] + l, m[5] + t), index });
                }
                if pages_here.is_empty() {
                    continue;
                }
                let page_of = |cx: f64, cy: f64| pages_here.iter().find(|p| cx >= p.r[0] && cx <= p.r[2] && cy >= p.r[1] && cy <= p.r[3]);
                for g in top.find_all("Guide") {
                    let (Some(loc), Some(o)) = (g.attr_f64("Location"), g.attr("Orientation")) else { continue };
                    let pg = &mut out.pages[pages_here[0].index];
                    if o == "Horizontal" { pg.h_guides.push(loc) } else { pg.v_guides.push(loc) }
                }
                let mut found = vec![];
                page_items(top, IDENT, 0, &mut found);
                for (item, gm) in found {
                    let kind = item.local();
                    let sub = moved(shape_points(item), gm);
                    let Some(b) = bounds_pts(&sub) else { continue };
                    let Some(pg) = page_of((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0) else {
                        off_page += 1;
                        continue;
                    };
                    let rel = |p: (f64, f64)| (p.0 - pg.origin.0, p.1 - pg.origin.1);
                    let rect = [b[0] - pg.origin.0, b[1] - pg.origin.1, (b[2] - b[0]).max(0.01), (b[3] - b[1]).max(0.01)];
                    if kind == "TextFrame" {
                        frs.push(Fr {
                            story: item.attr("ParentStory").unwrap_or("").to_string(),
                            id: item.attr("Self").unwrap_or("").to_string(),
                            prev: none(item.attr("PreviousTextFrame")),
                            next: none(item.attr("NextTextFrame")),
                            frame: ImportedFrame { page: pg.index, rect },
                            order: frs.len(),
                        });
                        continue;
                    }
                    let img = item.find_all("Image").next();
                    if kind == "Rectangle" && let Some(img) = img {
                        let embedded = prop_of(img, "Contents").map(|c| base64_decode(c.trim())).filter(|v| !v.is_empty());
                        let link = img.child("Link").and_then(|l| l.attr("LinkResourceURI")).filter(|_| embedded.is_none()).map(uri_to_path);
                        if embedded.is_none() && link.is_none() {
                            links_lost += 1;
                        }
                        out.pictures.push(ImportedPicture { page: pg.index, rect, embedded, link });
                        continue;
                    }
                    if item.find_all("PDF").next().is_some() || item.find_all("EPS").next().is_some() {
                        links_lost += 1;
                    }
                    let sub: Vec<_> = sub.into_iter().map(|(pts, c)| (pts.into_iter().map(|p| [rel(p[0]), rel(p[1]), rel(p[2])]).collect::<Vec<_>>(), c)).collect();
                    let shape_kind = match (kind, sub.first().map(|s| s.0.len())) {
                        ("Rectangle", _) => "rectangle",
                        ("Oval", _) => "oval",
                        ("GraphicLine", _) => "line",
                        _ => "polygon",
                    };
                    let gradient = item.attr("FillColor").and_then(|c| grads.get(c)).map(|g| ImportedGradient { angle: item.attr_f64("GradientFillAngle").unwrap_or(0.0), ..g.clone() });
                    let (opacity, shadow) = transparency(item, &sw);
                    out.shapes.push(ImportedShape {
                        gradient,
                        opacity,
                        shadow,
                        page: pg.index,
                        kind: shape_kind.to_string(),
                        subpaths: sub,
                        fill: rgb_attr(item, "FillColor"),
                        stroke: rgb_attr(item, "StrokeColor"),
                        weight: item.attr_f64("StrokeWeight").unwrap_or(1.0),
                    });
                }
            }
            _ => {}
        }
    }
    for (id, paras) in &story_paras_by_id {
        let mut mine: Vec<&Fr> = frs.iter().filter(|f| f.story == *id).collect();
        if mine.is_empty() {
            continue;
        }
        let mut ordered: Vec<&Fr> = vec![];
        let mut cur = mine.iter().position(|f| f.prev.is_empty());
        while let Some(i) = cur {
            let f = mine.remove(i);
            let next = f.next.clone();
            ordered.push(f);
            cur = mine.iter().position(|g| g.id == next);
            if ordered.len() > 10_000 {
                break;
            }
        }
        mine.sort_by_key(|f| f.order);
        ordered.extend(mine);
        out.stories.push(ImportedStory { text: plain(paras), paras: paras.clone(), frames: ordered.into_iter().map(|f| f.frame.clone()).collect() });
    }
    // A paragraph style here holds paragraph settings only: what it says about characters goes on the text.
    let styles: BTreeMap<String, ImportedStyle> = out.para_styles.iter().map(|s| (s.name.clone(), s.clone())).collect();
    for story in &mut out.stories {
        for para in &mut story.paras {
            let mut next = para.style.clone();
            for _ in 0..32 {
                let Some(style) = next.and_then(|n| styles.get(&n)) else { break };
                for run in &mut para.runs {
                    for (k, v) in style.attrs.iter().filter(|(k, _)| !is_para_key(k)) {
                        run.attrs.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
                next = style.based_on.clone();
            }
        }
    }
    if out.para_styles.iter().any(|s| s.attrs.keys().any(|k| !is_para_key(k))) {
        out.warnings.push("Fonts, sizes and colours in paragraph styles were applied to the text; the styles themselves keep the paragraph settings.".to_string());
    }
    for style in &mut out.para_styles {
        style.attrs.retain(|k, _| is_para_key(k));
    }
    let note = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}"));
    for w in [
        note(two_page_masters, "master spreads have two pages: only the first page's objects were imported."),
        note(off_page, "items off every page (on the pasteboard) were left out."),
        note(tables, "tables became lines of text with tabs between the cells."),
        note(footnotes, "footnotes were moved to the end of their stories."),
        note(specials, "special characters (section and other markers) were left out of the text."),
        note(links_lost, "pictures could not be loaded (no embedded data, a file that is missing, or a PDF or EPS): their frames are empty image frames."),
    ]
    .into_iter()
    .flatten()
    {
        out.warnings.push(w);
    }
    out.warnings.push("Imported from the formatting: fonts, size, leading, tracking, colour, underline, strikethrough, capitals, alignment, indents, spacing, hyphenation and tabs; on shapes also gradient fills, opacity and drop shadows. Drop caps, tints, other effects and effects on text frames or pictures were left out.".to_string());
    if out.pages.is_empty() {
        return Err("the package has no pages".to_string());
    }
    Ok(out)
}

// ---------- write ----------

struct OutFrame {
    id: NodeId,
    self_id: String,
    page: usize,
    rect: [f64; 4],
}

struct Para {
    style: Option<String>,
    attrs: Attrs,
    runs: Vec<(String, Option<String>, Attrs)>,
}

fn to_map<T: serde::Serialize>(v: &T) -> Attrs {
    match serde_json::to_value(v) {
        Ok(Value::Object(m)) => m,
        _ => Attrs::new(),
    }
}

fn set_char(e: &mut El, m: &Attrs, colors: &mut BTreeSet<[u8; 3]>) {
    let mut props = vec![];
    if let Some(v) = m.get("font_family").and_then(Value::as_str) {
        props.push(prop("AppliedFont", "string", v));
    }
    if let Some(v) = m.get("font_style").and_then(Value::as_str) {
        e.set_attr("FontStyle", v);
    }
    if let Some(v) = m.get("size").and_then(Value::as_f64) {
        e.set_attr("PointSize", num(v));
    }
    if let Some(v) = m.get("leading").and_then(Value::as_f64) {
        props.push(prop("Leading", "unit", num(v)));
    }
    if let Some(v) = m.get("tracking").and_then(Value::as_f64) {
        e.set_attr("Tracking", num(v));
    }
    if let Some(rgb) = m.get("fill").and_then(rgb_of_json) {
        colors.insert(rgb);
        e.set_attr("FillColor", color_self(rgb));
    }
    for (k, a) in [("underline", "Underline"), ("strikethrough", "StrikeThru")] {
        if let Some(v) = m.get(k).and_then(Value::as_bool) {
            e.set_attr(a, v);
        }
    }
    if let Some(v) = m.get("all_caps").and_then(Value::as_bool) {
        e.set_attr("Capitalization", if v { "AllCaps" } else { "Normal" });
    }
    if !props.is_empty() {
        let moved = std::mem::replace(e, El::new("x"));
        *e = with_props(moved, props);
    }
}

fn set_para(e: &mut El, m: &Attrs) {
    if let Some(j) = m.get("justify").and_then(Value::as_str)
        && let Some((_, i)) = JUSTIFY.iter().find(|(b, _)| *b == j)
    {
        e.set_attr("Justification", *i);
    }
    for (key, a) in [("left_indent", "LeftIndent"), ("right_indent", "RightIndent"), ("first_line_indent", "FirstLineIndent"), ("space_before", "SpaceBefore"), ("space_after", "SpaceAfter")] {
        if let Some(v) = m.get(key).and_then(Value::as_f64) {
            e.set_attr(a, num(v));
        }
    }
    if let Some(v) = m.get("hyphenate").and_then(Value::as_bool) {
        e.set_attr("Hyphenation", v);
    }
    let tabs = m.get("tabs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if !tabs.is_empty() {
        let mut list = El::new("TabList").with_attr("type", "list");
        for t in tabs {
            let text = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("");
            let align = TABS.iter().find(|(b, _)| *b == text("align")).map_or("LeftAlign", |(_, i)| *i);
            let mut item = El::new("ListItem").with_attr("type", "record");
            item.push(El::new("Alignment").with_attr("type", "enumeration").with_text(align));
            item.push(El::new("AlignmentCharacter").with_attr("type", "string").with_text(if text("alignOn").is_empty() { "." } else { text("alignOn") }));
            item.push(El::new("Leader").with_attr("type", "string").with_text(text("leader")));
            item.push(El::new("Position").with_attr("type", "unit").with_text(&num(t.get("position").and_then(Value::as_f64).unwrap_or(0.0))));
            list.push(item);
        }
        let mut props = El::new("Properties");
        props.push(list);
        e.push(props);
    }
}

/// One `<Properties>` child, holding everything the setters put in several.
fn merge_props(mut e: El) -> El {
    let mut all = vec![];
    e.children.retain_mut(|n| match n {
        Node::El(c) if c.local() == "Properties" => {
            all.append(&mut c.children);
            false
        }
        _ => true,
    });
    if !all.is_empty() {
        let mut props = El::new("Properties");
        props.children = all;
        e.children.insert(0, Node::El(props));
    }
    e
}

/// A shape's gradient fill as an IDML gradient named `id` among the resources, with its stops' colours.
fn gradient_el(g: &brum_color::GradientPaint, id: &str, colors: &mut BTreeSet<[u8; 3]>) -> El {
    let radial = matches!(g.gradient.kind, brum_color::GradientKind::Radial);
    let mut e = El::new("Gradient").with_attr("Self", id).with_attr("Type", if radial { "Radial" } else { "Linear" }).with_attr("Name", id.trim_start_matches("Gradient/"));
    for (i, stop) in g.gradient.stops.iter().enumerate() {
        let c = stop.color.to_rgb();
        let rgb = [c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        colors.insert(rgb);
        e.push(El::new("GradientStop").with_attr("Self", format!("{id}GradientStop{i}")).with_attr("StopColor", color_self(rgb)).with_attr("Location", num(f64::from(stop.offset) * 100.0)).with_attr("Midpoint", num(f64::from(stop.midpoint) * 100.0)));
    }
    e
}

/// An object's opacity and first drop shadow, when it has either.
fn transparency_el(opacity: f64, effects: &[brum_doc::Effect], colors: &mut BTreeSet<[u8; 3]>) -> Option<El> {
    let shadow = effects.iter().find(|e| e.visible && e.id == "stylize.dropShadow");
    if opacity >= 0.999 && shadow.is_none() {
        return None;
    }
    let mut set = El::new("TransparencySetting");
    set.push(El::new("BlendingSetting").with_attr("Opacity", num(opacity * 100.0)));
    if let Some(s) = shadow {
        let n = |k: &str, or: f64| s.params.get(k).and_then(Value::as_f64).unwrap_or(or);
        let hex = s.params.get("color").and_then(Value::as_str).unwrap_or("#000000").trim_start_matches('#');
        let channel = |i: usize| hex.get(i..i + 2).and_then(|v| u8::from_str_radix(v, 16).ok()).unwrap_or(0);
        let rgb = [channel(0), channel(2), channel(4)];
        colors.insert(rgb);
        let mode = s.params.get("mode").and_then(Value::as_str).unwrap_or("multiply");
        let mode = mode.chars().next().map(|f| f.to_ascii_uppercase().to_string() + mode.get(f.len_utf8()..).unwrap_or("")).unwrap_or_default();
        set.push(El::new("DropShadowSetting").with_attr("Mode", "Drop").with_attr("BlendMode", mode).with_attr("Opacity", num(n("opacity", 75.0))).with_attr("XOffset", num(n("x", 7.0))).with_attr("YOffset", num(n("y", 7.0))).with_attr("Size", num(n("blur", 5.0))).with_attr("EffectColor", color_self(rgb)));
    }
    Some(set)
}

fn story_part(self_id: &str, paras: &[Para], colors: &mut BTreeSet<[u8; 3]>) -> El {
    let mut story = El::new("Story").with_attr("Self", self_id).with_attr("TrackChanges", "false").with_attr("StoryTitle", "").with_attr("AppliedTOCStyle", "n").with_attr("AppliedNamedGrid", "n");
    for (i, para) in paras.iter().enumerate() {
        let mut psr = El::new("ParagraphStyleRange").with_attr("AppliedParagraphStyle", format!("ParagraphStyle/{}", para.style.as_deref().map_or("$ID/[No paragraph style]".to_string(), craft_idml::value::escape_id)));
        set_para(&mut psr, &para.attrs);
        let n = para.runs.len().max(1);
        for (k, run) in para.runs.iter().chain(std::iter::once(&(String::new(), None, Attrs::new())).filter(|_| para.runs.is_empty())).enumerate() {
            let mut csr = El::new("CharacterStyleRange").with_attr("AppliedCharacterStyle", format!("CharacterStyle/{}", run.1.as_deref().map_or("$ID/[No character style]".to_string(), craft_idml::value::escape_id)));
            set_char(&mut csr, &run.2, colors);
            for (j, piece) in run.0.split(PAGE_NUMBER).enumerate() {
                if j > 0 {
                    csr.push(Node::Pi { target: "ACE".to_string(), data: "18".to_string() });
                }
                if !piece.is_empty() {
                    csr.push(El::new("Content").with_text(piece));
                }
            }
            if k + 1 == n && i + 1 < paras.len() {
                csr.push(El::new("Br"));
            }
            psr.push(csr);
        }
        story.push(psr);
    }
    story
}

fn paras_of(runs: &[brum_doc::TextRun], para_styles: &[brum_doc::ParaStyle]) -> Vec<Para> {
    let mut paras: Vec<Para> = vec![];
    let mk = |i: usize| {
        let ps = para_styles.get(i).or(para_styles.last());
        let mut attrs = ps.map(to_map).unwrap_or_default();
        let style = ps.and_then(|p| p.style_name.clone());
        attrs.remove("style_name");
        Para { style, attrs, runs: vec![] }
    };
    let mut cur = mk(0);
    for r in runs {
        let mut attrs = to_map(&r.style);
        attrs.remove("style_name");
        let st = r.style.style_name.clone();
        for (k, piece) in r.text.split('\n').enumerate() {
            if k > 0 {
                let i = paras.len() + 1;
                paras.push(std::mem::replace(&mut cur, mk(i)));
            }
            if !piece.is_empty() {
                cur.runs.push((piece.to_string(), st.clone(), attrs.clone()));
            }
        }
    }
    paras.push(cur);
    paras
}

fn path_el(sub: &[SubPath], extra: &mut Vec<El>) -> El {
    let mut geo = El::new("PathGeometry");
    for sp in sub {
        let mut arr = El::new("PathPointArray");
        for a in sp.anchors.iter() {
            arr.push(
                El::new("PathPointType").with_attr("Anchor", point_str(a.p.x, a.p.y)).with_attr("LeftDirection", point_str(a.h_in.x, a.h_in.y)).with_attr("RightDirection", point_str(a.h_out.x, a.h_out.y)),
            );
        }
        let mut path = El::new("GeometryPathType").with_attr("PathOpen", if sp.closed { "false" } else { "true" });
        path.push(arr);
        geo.push(path);
    }
    extra.push(geo);
    let mut props = El::new("Properties");
    props.push(extra.remove(0));
    props
}

fn rect_sub(r: [f64; 4]) -> Vec<SubPath> {
    let [x0, y0, x1, y1] = r;
    let a = |x: f64, y: f64| Anchor::corner(Point::new(x, y));
    vec![SubPath::new(vec![a(x0, y0), a(x0, y1), a(x1, y1), a(x1, y0)], true)]
}

/// Writes the document's pages (in spreads when facing), masters, styles, text frames with their stories, shapes
/// and image frames as an IDML package. Returns the bytes and what was left out.
pub fn write(doc: &Document, name: &str) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut warnings: Vec<String> = vec![];
    let mut n: u64 = 0;
    let mut next = || {
        n += 1;
        uid(n)
    };
    let l = &doc.layout;
    let master_set: BTreeSet<NodeId> = l.pages.iter().flat_map(|p| p.master_items.iter().copied()).collect();
    // Image frames: a clipped group of a rectangle and a picture.
    let mut image_frames: Vec<(usize, NodeId, [f64; 4], NodeId)> = vec![]; // page, image node, frame rect, group
    let mut clip_paths: BTreeSet<NodeId> = BTreeSet::new();
    let page_of = |b: craft_geom::Rect| {
        let (cx, cy) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
        doc.artboards.iter().position(|a| cx >= a.rect.x0 && cx <= a.rect.x1 && cy >= a.rect.y0 && cy <= a.rect.y1)
    };
    doc.walk(|node| {
        if let NodeKind::Group { children, clip: true } = &node.kind {
            let img = children.iter().find(|c| matches!(c.kind, NodeKind::Image(_)));
            let path = children.iter().find(|c| matches!(c.kind, NodeKind::Path { .. }));
            if let (Some(img), Some(path)) = (img, path)
                && let Some(b) = doc.bounds_of(&[path.id], false)
                && let Some(pi) = page_of(b)
            {
                let a = doc.artboards[pi].rect;
                clip_paths.insert(path.id);
                image_frames.push((pi, img.id, [b.x0 - a.x0, b.y0 - a.y0, b.x1 - a.x0, b.y1 - a.y0], node.id));
            }
        }
    });
    let mut frames: Vec<OutFrame> = vec![];
    let mut shapes: Vec<(usize, NodeId)> = vec![];
    let (mut point_type, mut loose_images, mut other) = (0, 0, 0);
    doc.walk(|node| {
        if master_set.contains(&node.id) {
            return;
        }
        match &node.kind {
            NodeKind::Text(t) => {
                if !matches!(t.kind, TextKind::Area { .. }) {
                    point_type += 1;
                }
                if let Some(b) = doc.bounds_of(&[node.id], false)
                    && let Some(i) = page_of(b)
                {
                    let a = doc.artboards[i].rect;
                    frames.push(OutFrame { id: node.id, self_id: String::new(), page: i, rect: [b.x0 - a.x0, b.y0 - a.y0, b.width().max(1.0), b.height().max(1.0)] });
                }
            }
            NodeKind::Path { guide: false, clipping: false, .. } if !clip_paths.contains(&node.id) => match doc.bounds_of(&[node.id], false).and_then(page_of) {
                Some(i) => shapes.push((i, node.id)),
                None => other += 1,
            },
            NodeKind::Image(_) if !image_frames.iter().any(|f| f.1 == node.id) => loose_images += 1,
            _ => {}
        }
    });
    for f in &mut frames {
        f.self_id = next();
    }
    let mut colors: BTreeSet<[u8; 3]> = BTreeSet::new();
    // Stories: the layout's, then every other frame on its own.
    let mut stories: Vec<(String, Vec<usize>, Vec<Para>)> = vec![];
    let mut used = vec![false; frames.len()];
    for st in &doc.layout.stories {
        let idx: Vec<usize> = st.frames.iter().filter_map(|id| frames.iter().position(|f| f.id == *id)).collect();
        if idx.is_empty() {
            continue;
        }
        for i in &idx {
            used[*i] = true;
        }
        stories.push((next(), idx, paras_of(&st.fragment.runs, &st.fragment.paras)));
    }
    for (i, f) in frames.iter().enumerate() {
        if used[i] {
            continue;
        }
        let paras = match doc.node(f.id).map(|n| &n.kind) {
            Some(NodeKind::Text(t)) => paras_of(&t.runs, &t.paragraph_styles()),
            _ => vec![],
        };
        stories.push((next(), vec![i], paras));
    }
    let layer_id = next();
    let mut parts: Vec<(String, Vec<u8>)> = vec![("META-INF/container.xml".to_string(), craft_idml::CONTAINER_XML.as_bytes().to_vec())];
    // Masters.
    let master_ids: Vec<String> = doc.layout.masters.iter().map(|_| next()).collect();
    let mut master_parts: Vec<(String, El)> = vec![];
    let mut master_stories: Vec<(String, El)> = vec![];
    for (mi, m) in doc.layout.masters.iter().enumerate() {
        let (w, h) = doc.artboards.first().map_or((612.0, 792.0), |a| (a.rect.width(), a.rect.height()));
        let sid = &master_ids[mi];
        let mut sp = El::new("MasterSpread").with_attr("Self", sid).with_attr("Name", &m.name).with_attr("NamePrefix", "M").with_attr("BaseName", &m.name).with_attr("PageCount", 1).with_attr("ItemTransform", "1 0 0 1 0 0");
        let (ox, oy) = (-w / 2.0, -h / 2.0);
        let mut page = El::new("Page").with_attr("Self", next()).with_attr("GeometricBounds", format!("0 0 {} {}", num(h), num(w))).with_attr("ItemTransform", format!("1 0 0 1 {} {}", num(ox), num(oy))).with_attr("Name", "M").with_attr("AppliedMaster", "n");
        page.push(
            El::new("MarginPreference").with_attr("ColumnCount", m.columns).with_attr("ColumnGutter", num(m.gutter)).with_attr("Top", num(m.margins.top)).with_attr("Bottom", num(m.margins.bottom)).with_attr("Left", num(m.margins.left)).with_attr("Right", num(m.margins.right)),
        );
        sp.push(page);
        for it in &m.items {
            match it {
                MasterItem::Rect { rect, fill } => {
                    colors.insert(*fill);
                    let mut e = El::new("Rectangle").with_attr("Self", next()).with_attr("ItemLayer", &layer_id).with_attr("FillColor", color_self(*fill)).with_attr("StrokeColor", "Swatch/None").with_attr("ItemTransform", "1 0 0 1 0 0");
                    let mut x = vec![];
                    e.push(path_el(&rect_sub([rect[0] + ox, rect[1] + oy, rect[0] + rect[2] + ox, rect[1] + rect[3] + oy]), &mut x));
                    sp.push(e);
                }
                MasterItem::Text { rect, text, size, color, align } => {
                    let story_id = next();
                    let attrs: Attrs = [("size".to_string(), json!(size)), ("fill".to_string(), paint_json(*color))].into_iter().collect();
                    let just = match align {
                        MasterAlign::Left => "Left",
                        MasterAlign::Center => "Center",
                        MasterAlign::Right => "Right",
                    };
                    let pattrs: Attrs = [("justify".to_string(), json!(just))].into_iter().collect();
                    let para = Para { style: None, attrs: pattrs, runs: vec![(text.clone(), None, attrs)] };
                    let mut root = part_root("Story");
                    root.push(story_part(&story_id, &[para], &mut colors));
                    master_stories.push((story_id.clone(), root));
                    let mut e = El::new("TextFrame").with_attr("Self", next()).with_attr("ParentStory", &story_id).with_attr("PreviousTextFrame", "n").with_attr("NextTextFrame", "n").with_attr("ContentType", "TextType").with_attr("ItemLayer", &layer_id).with_attr("ItemTransform", "1 0 0 1 0 0");
                    let mut x = vec![];
                    e.push(path_el(&rect_sub([rect[0] + ox, rect[1] + oy, rect[0] + rect[2] + ox, rect[1] + rect[3] + oy]), &mut x));
                    sp.push(e);
                }
            }
        }
        let mut root = part_root("MasterSpread");
        root.push(sp);
        master_parts.push((format!("MasterSpreads/MasterSpread_{sid}.xml"), root));
    }
    // Styles.
    let mut rp = El::new("RootParagraphStyleGroup").with_attr("Self", "u_rp");
    rp.push(El::new("ParagraphStyle").with_attr("Self", "ParagraphStyle/$ID/[No paragraph style]").with_attr("Name", "$ID/[No paragraph style]"));
    let mut rc = El::new("RootCharacterStyleGroup").with_attr("Self", "u_rc");
    rc.push(El::new("CharacterStyle").with_attr("Self", "CharacterStyle/$ID/[No character style]").with_attr("Name", "$ID/[No character style]"));
    for (kind, defs, root, tag, tagp) in [("para", &doc.para_styles, &mut rp, "ParagraphStyle", "ParagraphStyle"), ("char", &doc.char_styles, &mut rc, "CharacterStyle", "CharacterStyle")] {
        for d in defs.iter() {
            let mut e = El::new(tag).with_attr("Self", format!("{tagp}/{}", craft_idml::value::escape_id(&d.name))).with_attr("Name", &d.name);
            if kind == "para" {
                set_para(&mut e, &d.attrs);
            }
            set_char(&mut e, &d.attrs, &mut colors);
            if let Some(b) = doc.layout.style_bases.get(&format!("{kind}:{}", d.name)) {
                let moved = std::mem::replace(&mut e, El::new("x"));
                e = with_props(moved, vec![prop("BasedOn", "object", format!("{tagp}/{}", craft_idml::value::escape_id(b)))]);
            }
            root.push(merge_props(e));
        }
    }
    let mut styles = part_root("Styles");
    styles.push(rp);
    styles.push(rc);
    let mut gradient_parts: Vec<El> = vec![];
    // Spreads, grouped as the layout groups them.
    let mut spread_parts: Vec<(String, El)> = vec![];
    let mut story_frame_pos: BTreeMap<usize, (String, Option<usize>, Option<usize>)> = BTreeMap::new(); // frame index -> story, prev, next
    for (sid, idx, _) in &stories {
        for (k, fi) in idx.iter().enumerate() {
            story_frame_pos.insert(*fi, (sid.clone(), (k > 0).then(|| idx[k - 1]), idx.get(k + 1).copied()));
        }
    }
    let total = doc.artboards.len();
    let mut i = 0;
    while i < total {
        let range = doc.layout.spread_of(i, total);
        let sid = next();
        let pages_in = range.len();
        let mut sp = El::new("Spread").with_attr("Self", &sid).with_attr("PageCount", pages_in).with_attr("BindingLocation", if pages_in == 2 { 1 } else { 0 }).with_attr("AllowPageShuffle", "true").with_attr("ItemTransform", "1 0 0 1 0 0").with_attr("ShowMasterItems", "true");
        let mut offsets: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for pi in range.clone() {
            let a = &doc.artboards[pi];
            let (w, h) = (a.rect.width(), a.rect.height());
            let tx = if pages_in == 2 { if doc.layout.is_left_hand(pi) { -w } else { 0.0 } } else if doc.layout.facing && doc.layout.is_left_hand(pi) { -w } else if doc.layout.facing { 0.0 } else { -w / 2.0 };
            let ty = -h / 2.0;
            offsets.insert(pi, (tx, ty));
            let setup = doc.layout.page(a.id);
            let applied = setup.and_then(|s| s.master).and_then(|m| doc.layout.masters.iter().position(|x| x.id == m)).map_or("n".to_string(), |k| master_ids[k].clone());
            let mut page = El::new("Page").with_attr("Self", next()).with_attr("GeometricBounds", format!("0 0 {} {}", num(h), num(w))).with_attr("ItemTransform", format!("1 0 0 1 {} {}", num(tx), num(ty))).with_attr("Name", doc.layout.page_number(pi)).with_attr("AppliedMaster", applied).with_attr("OverrideList", "");
            if let Some(s) = setup {
                let s = if doc.layout.is_left_hand(pi) { let mut c = s.clone(); std::mem::swap(&mut c.margins.left, &mut c.margins.right); c } else { s.clone() };
                // IDML margins on a left-hand page are inside/outside by the page's side; the same mirror is read back.
                let (left, right) = if doc.layout.is_left_hand(pi) { (s.margins.right, s.margins.left) } else { (s.margins.left, s.margins.right) };
                page.push(El::new("MarginPreference").with_attr("ColumnCount", s.columns).with_attr("ColumnGutter", num(s.gutter)).with_attr("Top", num(s.margins.top)).with_attr("Bottom", num(s.margins.bottom)).with_attr("Left", num(left)).with_attr("Right", num(right)).with_attr("ColumnDirection", "Horizontal"));
            }
            sp.push(page);
            if let Some(s) = setup {
                for y in &s.h_guides {
                    sp.push(El::new("Guide").with_attr("Self", next()).with_attr("Orientation", "Horizontal").with_attr("Location", num(*y)).with_attr("FitToPage", "true").with_attr("ViewThreshold", "5").with_attr("Locked", "false"));
                }
                for x in &s.v_guides {
                    sp.push(El::new("Guide").with_attr("Self", next()).with_attr("Orientation", "Vertical").with_attr("Location", num(*x)).with_attr("FitToPage", "true").with_attr("ViewThreshold", "5").with_attr("Locked", "false"));
                }
            }
        }
        for pi in range.clone() {
            let (ox, oy) = offsets[&pi];
            let a = doc.artboards[pi].rect;
            for (fi, f) in frames.iter().enumerate().filter(|(_, f)| f.page == pi) {
                let (sid2, prev, nxt) = story_frame_pos.get(&fi).cloned().unwrap_or_default();
                let [x, y, fw, fh] = f.rect;
                let mut tf = El::new("TextFrame")
                    .with_attr("Self", &f.self_id)
                    .with_attr("ParentStory", sid2)
                    .with_attr("PreviousTextFrame", prev.map_or("n".to_string(), |j| frames[j].self_id.clone()))
                    .with_attr("NextTextFrame", nxt.map_or("n".to_string(), |j| frames[j].self_id.clone()))
                    .with_attr("ContentType", "TextType")
                    .with_attr("ItemLayer", &layer_id)
                    .with_attr("ItemTransform", "1 0 0 1 0 0");
                let mut x_ = vec![];
                tf.push(path_el(&rect_sub([x + ox, y + oy, x + fw + ox, y + fh + oy]), &mut x_));
                sp.push(tf);
            }
            for (_, id) in shapes.iter().filter(|s| s.0 == pi) {
                let Some(node) = doc.node(*id) else { continue };
                let NodeKind::Path { path, .. } = &node.kind else { continue };
                let moved: Vec<SubPath> = path
                    .subpaths
                    .iter()
                    .map(|sp| {
                        let anchors: Vec<Anchor> = sp
                            .anchors
                            .iter()
                            .map(|an| {
                                let t = |p: Point| Point::new(p.x - a.x0 + ox, p.y - a.y0 + oy);
                                Anchor { p: t(an.p), h_in: t(an.h_in), h_out: t(an.h_out), kind: an.kind }
                            })
                            .collect();
                        SubPath::new(anchors, sp.closed)
                    })
                    .collect();
                let sub0 = path.subpaths.first();
                let count = sub0.map_or(0, |s| s.anchors.len());
                let handles = sub0.is_some_and(|s| s.anchors.iter().any(|a| a.has_in() || a.has_out()));
                let tag = match (path.subpaths.len(), count, handles, sub0.is_some_and(|s| s.closed)) {
                    (1, 4, false, true) => "Rectangle",
                    (1, 4, true, true) => "Oval",
                    (1, 2, false, false) => "GraphicLine",
                    _ => "Polygon",
                };
                let mut e = El::new(tag).with_attr("Self", next()).with_attr("ItemLayer", &layer_id).with_attr("ItemTransform", "1 0 0 1 0 0");
                let fill = node.appearance.fill().and_then(|f| rgb_of_paint(&f.paint));
                let stroke = node.appearance.stroke().and_then(|s| rgb_of_paint(&s.paint).map(|c| (c, s.width)));
                for c in fill.iter().chain(stroke.iter().map(|s| &s.0)) {
                    colors.insert(*c);
                }
                e.set_attr("FillColor", fill.map_or("Swatch/None".to_string(), color_self));
                if let Some(Paint::Gradient(g)) = node.appearance.fill().map(|f| &f.paint) {
                    let gid = format!("Gradient/{}", next());
                    e.set_attr("FillColor", &gid);
                    e.set_attr("GradientFillAngle", num(g.angle));
                    gradient_parts.push(gradient_el(g, &gid, &mut colors));
                }
                let set = transparency_el(f64::from(node.opacity), &node.appearance.effects, &mut colors);
                e.set_attr("StrokeColor", stroke.map_or("Swatch/None".to_string(), |s| color_self(s.0)));
                if let Some((_, w)) = stroke {
                    e.set_attr("StrokeWeight", num(w));
                }
                let mut x_ = vec![];
                e.push(path_el(&moved, &mut x_));
                if let Some(set) = set {
                    e.push(set);
                }
                sp.push(e);
            }
            for (_, img, r, _) in image_frames.iter().filter(|f| f.0 == pi) {
                let Some(NodeKind::Image(im)) = doc.node(*img).map(|n| &n.kind) else { continue };
                let mut e = El::new("Rectangle").with_attr("Self", next()).with_attr("ItemLayer", &layer_id).with_attr("ContentType", "GraphicType").with_attr("FillColor", "Swatch/None").with_attr("StrokeColor", "Swatch/None").with_attr("ItemTransform", "1 0 0 1 0 0");
                let mut x_ = vec![];
                e.push(path_el(&rect_sub([r[0] + ox, r[1] + oy, r[2] + ox, r[3] + oy]), &mut x_));
                let co = im.xf.as_coeffs();
                let m = [co[0], co[1], co[2], co[3], co[4] - a.x0 + ox, co[5] - a.y0 + oy];
                let mut image = El::new("Image").with_attr("Self", next()).with_attr("ItemTransform", craft_idml::value::matrix_str(&m)).with_attr("ImageRenderingIntent", "UseColorSettings");
                if let Some(b) = doc.images.get(&im.key) {
                    let mut p = El::new("Properties");
                    p.push(prop("Contents", "binary", b64(&b.bytes)));
                    image.push(p);
                    image.push(El::new("Link").with_attr("Self", next()).with_attr("LinkResourceURI", format!("file:embedded-{}", im.key)).with_attr("StoredState", "Embedded").with_attr("LinkResourceFormat", "$ID/Image"));
                }
                e.push(image);
                sp.push(e);
            }
        }
        let mut root = part_root("Spread");
        root.push(sp);
        spread_parts.push((format!("Spreads/Spread_{sid}.xml"), root));
        i = range.end;
    }
    // Story parts.
    let mut story_parts: Vec<(String, El)> = vec![];
    for (sid, _, paras) in &stories {
        let mut root = part_root("Story");
        root.push(story_part(sid, paras, &mut colors));
        story_parts.push((sid.clone(), root));
    }
    let mut graphic = part_root("Graphic");
    graphic.push(El::new("Color").with_attr("Self", "Color/Black").with_attr("Model", "Process").with_attr("Space", "CMYK").with_attr("ColorValue", "0 0 0 100").with_attr("Name", "Black"));
    for sw in doc.swatches.iter() {
        if let Some(rgb) = rgb_of_paint(&sw.paint) {
            graphic.push(El::new("Color").with_attr("Self", format!("Color/sw_{}", craft_idml::value::escape_id(&sw.name))).with_attr("Model", "Process").with_attr("Space", "RGB").with_attr("ColorValue", format!("{} {} {}", rgb[0], rgb[1], rgb[2])).with_attr("Name", &sw.name));
        }
    }
    for c in &colors {
        graphic.push(El::new("Color").with_attr("Self", color_self(*c)).with_attr("Model", "Process").with_attr("Space", "RGB").with_attr("ColorValue", format!("{} {} {}", c[0], c[1], c[2])).with_attr("Name", color_self(*c).trim_start_matches("Color/")));
    }
    for g in gradient_parts {
        graphic.push(g);
    }
    let all_stories: Vec<String> = stories.iter().map(|s| s.0.clone()).chain(master_stories.iter().map(|s| s.0.clone())).collect();
    let mut dm = designmap_root(&next(), &all_stories.join(" "), name, "0 0", &layer_id);
    for (k, src) in [("Graphic", "Resources/Graphic.xml"), ("Fonts", "Resources/Fonts.xml"), ("Styles", "Resources/Styles.xml"), ("Preferences", "Resources/Preferences.xml")] {
        dm.push(designmap_include(k, src));
    }
    dm.push(El::new("Layer").with_attr("Self", &layer_id).with_attr("Name", "Layer 1").with_attr("Visible", "true").with_attr("Locked", "false").with_attr("IgnoreWrap", "false").with_attr("ShowGuides", "true").with_attr("LockGuides", "false").with_attr("UI", "true").with_attr("Expendable", "true").with_attr("Printable", "true"));
    parts.push(("Resources/Graphic.xml".to_string(), part_xml(&graphic)));
    parts.push(("Resources/Fonts.xml".to_string(), part_xml(&part_root("Fonts"))));
    parts.push(("Resources/Styles.xml".to_string(), part_xml(&styles)));
    parts.push(("Resources/Preferences.xml".to_string(), part_xml(&part_root("Preferences"))));
    for (n, root) in master_parts.iter().chain(spread_parts.iter()) {
        parts.push((n.clone(), part_xml(root)));
        dm.push(designmap_include(if n.starts_with("Master") { "MasterSpread" } else { "Spread" }, n));
    }
    for (sid, root) in story_parts.iter().chain(master_stories.iter()) {
        let n = format!("Stories/Story_{sid}.xml");
        parts.push((n.clone(), part_xml(root)));
        dm.push(designmap_include("Story", &n));
    }
    parts.insert(0, ("designmap.xml".to_string(), designmap_xml(&dm)));
    let bytes = write_package(&parts).map_err(|e| e.to_string())?;
    if point_type > 0 {
        warnings.push(format!("{point_type} point type objects were written as text frames of their size."));
    }
    if loose_images > 0 {
        warnings.push(format!("{loose_images} images outside a frame were not written; put them in an image frame."));
    }
    if other > 0 {
        warnings.push(format!("{other} objects off every page were not written."));
    }
    warnings.push("Shapes keep gradient fills, opacity and a drop shadow. Other effects, blend modes, gradient strokes and everything else the Layout studio does not hold were not written; objects in groups are written flat.".to_string());
    let _ = Color::BLACK;
    Ok((bytes, warnings))
}
