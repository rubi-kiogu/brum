//! The Pixel studio's commands. A pixel layer is an image object in the same layer tree as the vector art,
//! whose key starts with `px-` and whose pixels a tiled surface (`brum-pixel`) holds while they are edited.
//! Each edit makes a new image (its key comes from the file's bytes), so one document and one undo history
//! serve every studio, and a saved file holds a plain PNG that an older Brum opens as an ordinary image.

use std::sync::Arc;

use brum_color::{Color, Paint};
use brum_doc::{Appearance, ImageBlob, ImageObject, Node, NodeId, NodeKind, OpacityMask};
use brum_pixel::{Adjust, Region, Surface, adjust, brush, cache, fill, png};
use craft_geom::{Affine, Point, Rect};
use serde_json::{Value, json};

use super::{CommandSpec, Result, Session, bad, cmd, f64_or, has_doc, str_param, targets};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "pixel.newLayer",
            "New Pixel Layer",
            ["Layer"],
            None,
            "{width?, height? (pixels; default the first artboard's size), x?, y? (document point of its top-left; default the artboard's), name?, color?: \"#rrggbb\" (default transparent)} → {id, width, height, warning?}: an empty pixel layer at the top of the layer tree. A size past the limit (4096 a side, 4 megapixels on the web, 12 on desktop) is made smaller and stretched to cover the same area, and the result says so",
            has_doc,
            new_layer
        ),
        cmd!(
            "pixel.stroke",
            "Brush Stroke",
            ["Pixel"],
            None,
            "{points: [[x, y, pressure?], …] (document points), size=20 (pixels across), hardness=0.8 (0 soft to 1 hard), opacity=1, color?: \"#rrggbb\" (default the fill colour), erase?: bool, preview?: bool (a live preview for a tool's drag: shows the stroke without making the image file, which the stroke's last, non-preview call does), id? (default: the selected pixel layer; with none, a new layer over the first artboard)} → {id, changed: [x0, y0, x1, y1]?}. The stroke stays inside the pixel selection",
            has_doc,
            stroke
        ),
        cmd!(
            "pixel.fill",
            "Fill Area",
            ["Pixel"],
            None,
            "{x, y (document point), tolerance=32 (0 to 255, per channel), opacity=1, color?: \"#rrggbb\" (default the fill colour), id?} → {id, filled: pixels}. Fills the touching pixels of nearly the same colour, inside the pixel selection. Edges are not smoothed",
            has_doc,
            fill_area
        ),
        cmd!(
            "pixel.select",
            "Pixel Selection",
            ["Pixel"],
            None,
            "{shape: rect|ellipse|clear, x, y, width, height (document points)} → {selection}. The selection limits the brush, fill and adjustments. It is not an undo step and is not saved with the file. A layer that is turned or sheared cannot be edited inside a selection yet: those commands refuse",
            has_doc,
            select
        ),
        cmd!(
            "pixel.adjust",
            "Adjust Pixels",
            ["Pixel"],
            None,
            "{kind: brightnessContrast|hueSaturation|levels|invert, brightness?, contrast? (-100..100), hue? (-180..180), saturation?, lightness? (-100..100), black? (0..255), white? (0..255), gamma? (0.1..10), id?} → {id, changed: pixels}. Applied at once to the layer, inside the pixel selection; it is not a live adjustment layer",
            has_doc,
            adjust_pixels
        ),
        cmd!(
            "pixel.mask",
            "Mask Layer From Selection",
            ["Pixel"],
            None,
            "{id?, invert?: bool} → {id}. Hides what lies outside the pixel selection (inside it with `invert`) with a live opacity mask: the pixels are kept, and pixel.removeMask shows them all again. Replaces a mask the layer already has",
            has_doc,
            add_mask
        ),
        cmd!(
            "pixel.removeMask",
            "Remove Layer Mask",
            ["Pixel"],
            None,
            "{id?} → {id}. Takes the mask off and shows the whole layer again",
            has_doc,
            remove_mask
        ),
        cmd!(
            "pixel.rasterize",
            "Make Pixel Layer",
            ["Pixel"],
            None,
            "{ids?|id? (default: the selection)} → {converted: [ids], skipped: [{id, why}]}. Turns placed PNG, JPEG and other embedded images into pixel layers, so the Pixel tools can paint on them. A JPEG is kept as lossless PNG afterwards (the file grows). Linked images are skipped",
            has_doc,
            rasterize
        ),
        cmd!(
            query "pixel.info",
            "Pixel Layer Info",
            ["Pixel"],
            None,
            "{id?} → {id, width, height, isPixelLayer, tilesUsed, selection, maxSide, maxPixels}",
            has_doc,
            info
        ),
    ]
}

const MAX_POINTS: usize = 20_000;

/// A pixel layer's image key.
pub fn is_pixel_key(key: &str) -> bool {
    key.starts_with("px-")
}

struct Target {
    /// The node, or none for a layer a stroke makes (a new layer over the first artboard).
    id: Option<NodeId>,
    xf: Affine,
    surf: Surface,
    /// The image key the surface came from (empty for a layer a stroke makes).
    key: String,
}

fn parse_color(v: Option<&str>) -> Option<[u8; 3]> {
    let h = v?.trim().trim_start_matches('#');
    let n = match h.len() {
        6 => u32::from_str_radix(h, 16).ok()?,
        3 => {
            let x = u32::from_str_radix(h, 16).ok()?;
            ((x >> 8 & 0xf) * 17) << 16 | ((x >> 4 & 0xf) * 17) << 8 | (x & 0xf) * 17
        }
        _ => return None,
    };
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// The colour a stroke or fill takes when none is given: the active proxy of the Color panel (Fill or Stroke).
pub fn brush_color(s: &Session) -> [u8; 3] {
    let active = if s.fill_active { &s.paint.fill } else { &s.paint.stroke };
    match active {
        Paint::Solid { color, .. } => {
            let [r, g, b, _] = color.to_rgba8(1.0);
            [r, g, b]
        }
        _ => [0x2d, 0x28, 0x25],
    }
}

fn color_of(s: &Session, p: &Value, c: &str) -> Result<[u8; 3]> {
    if let Some(v) = str_param(p, "color") {
        return parse_color(Some(v)).ok_or_else(|| bad(c, "`color` must be a hex colour such as \"#2d2825\""));
    }
    Ok(brush_color(s))
}

fn first_artboard(s: &Session) -> Result<Rect> {
    Ok(s.doc()?.doc.artboards.first().map_or(Rect::new(0.0, 0.0, 1024.0, 768.0), |a| a.rect))
}

/// A blank surface of `w` × `h` pixels that covers `area`, made smaller (never above the limits) when the area
/// is large; the transform puts it on `area`. The second value says what was reduced.
fn blank_for(area: Rect, w: u32, h: u32) -> Result<(Surface, Affine, Option<String>)> {
    let (mut sw, mut sh) = (w.max(1), h.max(1));
    let mut warning = None;
    if Surface::check_size(sw, sh).is_err() {
        let by_side = f64::from(brum_pixel::surface::MAX_SIDE) / f64::from(sw.max(sh));
        let by_area = (brum_pixel::surface::MAX_PIXELS as f64 / (f64::from(sw) * f64::from(sh))).sqrt();
        let k = by_side.min(by_area).min(1.0);
        sw = ((f64::from(sw) * k).floor() as u32).max(1);
        sh = ((f64::from(sh) * k).floor() as u32).max(1);
        warning = Some(format!(
            "A pixel layer holds at most {} pixels a side and {} megapixels here: this one is {sw} × {sh} pixels, stretched over the area you asked for ({w} × {h}), so it is softer than asked",
            brum_pixel::surface::MAX_SIDE,
            brum_pixel::surface::MAX_PIXELS / 1_000_000
        ));
    }
    let surf = Surface::new(sw, sh).map_err(|e| bad("pixel", e.to_string()))?;
    let xf = Affine::translate((area.x0, area.y0)) * Affine::scale_non_uniform(area.width().max(1.0) / f64::from(sw), area.height().max(1.0) / f64::from(sh));
    Ok((surf, xf, warning))
}

/// The surface of an image: from the cache, else decoded from its file in the document.
fn surface_of(s: &Session, im: &ImageObject, c: &str) -> Result<Surface> {
    if let Some(a) = cache::get(&im.key) {
        return Ok((*a).clone());
    }
    let d = &s.doc()?.doc;
    let blob = d.images.get(&im.key).ok_or_else(|| bad(c, "the image's pixels are not in the document"))?;
    if blob.is_proxy() {
        return Err(bad(c, "this image is a preview of a linked file; embed it first"));
    }
    let surf = png::decode(&blob.bytes).map_err(|e| bad(c, e.to_string()))?;
    cache::put(&im.key, Arc::new(surf.clone()));
    Ok(surf)
}

/// The image to edit: `id`, else the first selected image. `make`: with none, a new layer over the first
/// artboard (a stroke on an empty page).
fn target(s: &Session, p: &Value, c: &str, make: bool) -> Result<Target> {
    let ids = targets(s, p)?;
    let d = &s.doc()?.doc;
    for id in &ids {
        let Some(n) = d.node(*id) else { continue };
        if let NodeKind::Image(im) = &n.kind {
            if im.link.is_some() {
                return Err(bad(c, "a linked image can't be painted on: embed it first (Links panel)"));
            }
            if !n.visible || n.locked {
                return Err(bad(c, "the pixel layer is hidden or locked"));
            }
            let surf = surface_of(s, im, c)?;
            return Ok(Target { id: Some(*id), xf: im.xf, surf, key: im.key.clone() });
        }
    }
    if !make {
        return Err(bad(c, "select a pixel layer (or a placed image) first, or make one with New Pixel Layer"));
    }
    let a = first_artboard(s)?;
    let (surf, xf, _) = blank_for(a, a.width().round().max(1.0) as u32, a.height().round().max(1.0) as u32)?;
    Ok(Target { id: None, xf, surf, key: String::new() })
}

/// Writes `surf` as the new pixels of the target (or makes the layer) as one undo step.
fn commit(s: &mut Session, label: &str, t: &Target, surf: Surface, name: Option<&str>) -> Result<NodeId> {
    let bytes = png::encode(&surf).map_err(|e| bad("pixel", e.to_string()))?;
    let blob = ImageBlob::png(bytes);
    let key = format!("px-{}", blob.content_key());
    let (w, h) = (surf.width(), surf.height());
    cache::put(&key, Arc::new(surf));
    install(s, label, t, key, blob, (w, h), name)
}

/// Puts the image `key` (its file `blob`) on the target's node, or makes the layer, as one edit.
fn install(s: &mut Session, label: &str, t: &Target, key: String, blob: ImageBlob, (w, h): (u32, u32), name: Option<&str>) -> Result<NodeId> {
    let (id0, xf) = (t.id, t.xf);
    let name = name.map(str::to_string);
    s.edit(label, |d, sel| {
        d.images.insert(key.clone(), blob);
        let im = ImageObject { key, width: w, height: h, xf, link: None, placement: Default::default(), pixels: None };
        let id = match id0 {
            Some(id) => {
                if let Some(n) = d.node_mut(id) {
                    n.kind = NodeKind::Image(Box::new(im));
                }
                id
            }
            None => {
                let id = d.alloc_id();
                let mut n = Node::new(id, NodeKind::Image(Box::new(im)));
                n.name = Some(name.clone().unwrap_or_else(|| "Pixel layer".to_string()));
                d.insert(d.default_layer(), usize::MAX, n)?;
                sel.set([id]);
                id
            }
        };
        Ok(id)
    })
}

static LIVE_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A live preview of a stroke: the renderer is handed the pixels directly (no PNG is made or read), under a
/// small stand-in file that the real commit at the end of the stroke replaces. Falls back to a real commit when
/// the renderer won't keep pixels this large.
fn commit_live(s: &mut Session, label: &str, t: &Target, surf: Surface) -> Result<NodeId> {
    let n = LIVE_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (w, h) = (surf.width(), surf.height());
    let stand_in = Surface::new(1, 1).ok().and_then(|one| png::encode(&one).ok());
    let rgba = image::RgbaImage::from_raw(w, h, surf.to_rgba());
    if let (Some(mut bytes), Some(rgba)) = (stand_in, rgba) {
        // A command run on the preview image reads its pixels from here, not from the stand-in file.
        cache::put(&format!("px-live-{n}"), Arc::new(surf.clone()));
        bytes.extend_from_slice(&n.to_le_bytes());
        let blob = ImageBlob::png(bytes);
        if brum_render::keep_decoded_image(&blob, image::DynamicImage::ImageRgba8(rgba)) {
            return install(s, label, t, format!("px-live-{n}"), blob, (w, h), None);
        }
    }
    commit(s, label, t, surf, None)
}

struct Live {
    sig: String,
    stroke: brush::LiveStroke,
}

static LIVE: std::sync::Mutex<Option<Live>> = std::sync::Mutex::new(None);

/// The document's pixel selection.
fn sel_of(s: &Session) -> Option<brum_doc::PixelSelection> {
    s.doc().ok()?.doc.pixel_selection
}

/// The pixel selection in a layer's own pixels.
fn region_for(s: &Session, xf: Affine, w: u32, h: u32, c: &str) -> Result<Region> {
    let Some(m) = sel_of(s) else { return Ok(Region::All) };
    let k = xf.as_coeffs();
    if k[1].abs() > 1e-9 || k[2].abs() > 1e-9 || k[0].abs() < 1e-12 || k[3].abs() < 1e-12 {
        return Err(bad(c, "this pixel layer is turned or sheared, so a selection can't limit the edit yet: clear the selection (pixel.select clear) or straighten the layer"));
    }
    let inv = xf.inverse();
    let (a, b) = (inv * Point::new(m.x0, m.y0), inv * Point::new(m.x1, m.y1));
    let (x0, x1) = (a.x.min(b.x) as f32, a.x.max(b.x) as f32);
    let (y0, y1) = (a.y.min(b.y) as f32, a.y.max(b.y) as f32);
    let _ = (w, h);
    Ok(if m.ellipse { Region::Ellipse { x0, y0, x1, y1 } } else { Region::Rect { x0, y0, x1, y1 } })
}

fn new_layer(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.newLayer";
    let a = first_artboard(s)?;
    let w = f64_or(p, "width", a.width()).round().max(1.0) as u32;
    let h = f64_or(p, "height", a.height()).round().max(1.0) as u32;
    let (x, y) = (f64_or(p, "x", a.x0), f64_or(p, "y", a.y0));
    let area = Rect::new(x, y, x + f64::from(w), y + f64::from(h));
    let (mut surf, xf, warning) = blank_for(area, w, h)?;
    if let Some(rgb) = str_param(p, "color").map(|c| parse_color(Some(c)).ok_or_else(|| bad(C, "`color` must be a hex colour"))).transpose()? {
        let (sw, sh) = (surf.width(), surf.height());
        for yy in 0..sh {
            for xx in 0..sw {
                surf.put(xx, yy, [rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
    let (sw, sh) = (surf.width(), surf.height());
    let t = Target { id: None, xf, surf: Surface::new(1, 1).map_err(|e| bad(C, e.to_string()))?, key: String::new() };
    let id = commit(s, "New Pixel Layer", &t, surf, str_param(p, "name"))?;
    let mut out = json!({ "id": id.0, "width": sw, "height": sh });
    if let Some(wn) = warning {
        out["warning"] = json!(wn);
    }
    Ok(out)
}

fn stroke(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.stroke";
    let pts = p.get("points").and_then(Value::as_array).filter(|a| !a.is_empty()).ok_or_else(|| bad(C, "`points` must be a list of [x, y] document points"))?;
    if pts.len() > MAX_POINTS {
        return Err(bad(C, format!("a stroke takes at most {MAX_POINTS} points")));
    }
    let mut t = target(s, p, C, true)?;
    let inv = t.xf.inverse();
    let scale = (t.xf.determinant().abs().sqrt()).max(1e-9) as f32;
    let mut dabs = Vec::with_capacity(pts.len());
    for v in pts {
        let a = v.as_array().filter(|a| a.len() >= 2).ok_or_else(|| bad(C, "each point is [x, y] or [x, y, pressure]"))?;
        let (x, y) = (a[0].as_f64().filter(|n| n.is_finite()), a[1].as_f64().filter(|n| n.is_finite()));
        let (Some(x), Some(y)) = (x, y) else { return Err(bad(C, "point numbers must be finite")) };
        let q = inv * Point::new(x, y);
        dabs.push(brush::Dab { x: q.x as f32, y: q.y as f32, pressure: a.get(2).and_then(Value::as_f64).unwrap_or(1.0) as f32 });
    }
    // `size` is in document points; the brush works in the layer's pixels.
    let size = f64_or(p, "size", 20.0).clamp(1.0, 2000.0) as f32 / scale;
    let b = brush::Brush {
        size,
        hardness: f64_or(p, "hardness", 0.8).clamp(0.0, 1.0) as f32,
        opacity: f64_or(p, "opacity", 1.0).clamp(0.0, 1.0) as f32,
        rgb: color_of(s, p, C)?,
        erase: p.get("erase").and_then(Value::as_bool).unwrap_or(false),
    };
    let region = region_for(s, t.xf, t.surf.width(), t.surf.height(), C)?;
    if p.get("preview").and_then(Value::as_bool) == Some(true) {
        let sig = format!("{:?}|{}|{:?}|{:?}|{:?}|{}x{}", t.id, t.key, t.xf.as_coeffs(), b, region, t.surf.width(), t.surf.height());
        let surf = {
            let mut g = LIVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if !matches!(&*g, Some(l) if l.sig == sig && l.stroke.n <= dabs.len()) {
                *g = Some(Live { sig, stroke: brush::LiveStroke::new(t.surf.clone(), b, region) });
            }
            let Some(l) = g.as_mut() else { return Err(bad(C, "no live stroke")) };
            let from = l.stroke.n;
            l.stroke.add(&dabs[from..]);
            l.stroke.n = dabs.len();
            l.stroke.surface().clone()
        };
        let id = commit_live(s, if b.erase { "Erase" } else { "Brush Stroke" }, &t, surf)?;
        return Ok(json!({ "id": id.0, "preview": true }));
    }
    let changed = brush::stroke(&mut t.surf, &dabs, &b, &region);
    let Some(ch) = changed else { return Err(bad(C, "the stroke is outside the pixel layer or the selection")) };
    let surf = std::mem::replace(&mut t.surf, Surface::new(1, 1).map_err(|e| bad(C, e.to_string()))?);
    let id = commit(s, if b.erase { "Erase" } else { "Brush Stroke" }, &t, surf, None)?;
    Ok(json!({ "id": id.0, "changed": [ch.0, ch.1, ch.2, ch.3] }))
}

fn fill_area(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.fill";
    let mut t = target(s, p, C, false)?;
    let q = t.xf.inverse() * Point::new(f64_or(p, "x", f64::NAN), f64_or(p, "y", f64::NAN));
    if !q.x.is_finite() || !q.y.is_finite() || q.x < 0.0 || q.y < 0.0 {
        return Err(bad(C, "the point is outside the pixel layer"));
    }
    let region = region_for(s, t.xf, t.surf.width(), t.surf.height(), C)?;
    let rgb = color_of(s, p, C)?;
    let tol = f64_or(p, "tolerance", 32.0).clamp(0.0, 255.0) as u8;
    let n = fill::flood(&mut t.surf, q.x as u32, q.y as u32, tol, rgb, f64_or(p, "opacity", 1.0) as f32, &region);
    if n == 0 {
        return Err(bad(C, "nothing to fill there: the point is outside the layer or the selection"));
    }
    let surf = std::mem::replace(&mut t.surf, Surface::new(1, 1).map_err(|e| bad(C, e.to_string()))?);
    let id = commit(s, "Fill Area", &t, surf, None)?;
    Ok(json!({ "id": id.0, "filled": n }))
}

fn select(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.select";
    match str_param(p, "shape") {
        Some("clear") => {
            if sel_of(s).is_some() {
                s.edit("Clear Pixel Selection", |d, _| {
                    d.pixel_selection = None;
                    Ok(())
                })?;
            }
            Ok(json!({ "selection": null }))
        }
        Some(shape @ ("rect" | "ellipse")) => {
            let (x, y, w, h) = (f64_or(p, "x", f64::NAN), f64_or(p, "y", f64::NAN), f64_or(p, "width", f64::NAN), f64_or(p, "height", f64::NAN));
            if ![x, y, w, h].iter().all(|n| n.is_finite()) || w == 0.0 || h == 0.0 {
                return Err(bad(C, "x, y, width and height are needed, and the size can't be 0"));
            }
            let m = brum_doc::PixelSelection { ellipse: shape == "ellipse", x0: x.min(x + w), y0: y.min(y + h), x1: x.max(x + w), y1: y.max(y + h) };
            s.edit(if m.ellipse { "Ellipse Selection" } else { "Rectangle Selection" }, |d, _| {
                d.pixel_selection = Some(m);
                Ok(())
            })?;
            Ok(json!({ "selection": { "shape": shape, "x": m.x0, "y": m.y0, "width": m.x1 - m.x0, "height": m.y1 - m.y0 } }))
        }
        _ => Err(bad(C, "`shape` must be rect, ellipse or clear")),
    }
}

fn adjust_pixels(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.adjust";
    let f = |k: &str, d: f64, lo: f64, hi: f64| f64_or(p, k, d).clamp(lo, hi) as f32;
    let a = match str_param(p, "kind") {
        Some("brightnessContrast") => Adjust::BrightnessContrast { brightness: f("brightness", 0.0, -100.0, 100.0), contrast: f("contrast", 0.0, -100.0, 100.0) },
        Some("hueSaturation") => Adjust::HueSaturation { hue: f("hue", 0.0, -180.0, 180.0), saturation: f("saturation", 0.0, -100.0, 100.0), lightness: f("lightness", 0.0, -100.0, 100.0) },
        Some("levels") => Adjust::Levels { black: f("black", 0.0, 0.0, 254.0) as u8, white: f("white", 255.0, 1.0, 255.0) as u8, gamma: f("gamma", 1.0, 0.1, 10.0) },
        Some("invert") => Adjust::Invert,
        _ => return Err(bad(C, "`kind` must be brightnessContrast, hueSaturation, levels or invert")),
    };
    let mut t = target(s, p, C, false)?;
    let region = region_for(s, t.xf, t.surf.width(), t.surf.height(), C)?;
    let n = adjust::apply(&mut t.surf, &a, &region);
    if n == 0 {
        return Err(bad(C, "no pixel changed: the layer is empty there, or the setting changes nothing"));
    }
    let surf = std::mem::replace(&mut t.surf, Surface::new(1, 1).map_err(|e| bad(C, e.to_string()))?);
    let label = match a {
        Adjust::BrightnessContrast { .. } => "Brightness/Contrast",
        Adjust::HueSaturation { .. } => "Hue/Saturation",
        Adjust::Levels { .. } => "Levels",
        Adjust::Invert => "Invert",
    };
    let id = commit(s, label, &t, surf, None)?;
    Ok(json!({ "id": id.0, "changed": n }))
}

/// The one object a mask goes on: `id`, else the first selected.
fn masked_node(s: &Session, p: &Value, c: &str) -> Result<NodeId> {
    let id = targets(s, p)?.first().copied();
    id.filter(|id| s.doc().is_ok_and(|st| st.doc.node(*id).is_some())).ok_or_else(|| bad(c, "select a layer or an object first"))
}

fn add_mask(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.mask";
    let id = masked_node(s, p, C)?;
    let m = sel_of(s).ok_or_else(|| bad(C, "select an area first: the Rectangle or Ellipse Selection tool"))?;
    let invert = p.get("invert").and_then(Value::as_bool).unwrap_or(false);
    let area = Rect::new(m.x0, m.y0, m.x1, m.y1);
    let shape = if m.ellipse { craft_geom::shapes::ellipse(area) } else { craft_geom::shapes::rectangle(area) };
    s.edit("Add Layer Mask", |d, _| {
        let white = Appearance::basic(Paint::solid(Color::WHITE), Paint::None, 1.0);
        let art = Node::path(d.alloc_id(), shape, white);
        let mut mask = OpacityMask::new(art, true);
        mask.invert = invert;
        // Inverting keeps what lies outside the shape, so it must not clip to it.
        mask.clip = !invert;
        if let Some(n) = d.node_mut(id) {
            n.extras_mut().mask = Some(Box::new(mask));
        }
        d.pixel_selection = None;
        Ok(())
    })?;
    Ok(json!({ "id": id.0 }))
}

fn remove_mask(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.removeMask";
    let id = masked_node(s, p, C)?;
    if s.doc()?.doc.node(id).is_none_or(|n| n.extras().mask.is_none()) {
        return Err(bad(C, "this object has no mask"));
    }
    s.edit("Remove Layer Mask", |d, _| {
        if let Some(n) = d.node_mut(id) {
            n.extras_mut().mask = None;
        }
        Ok(())
    })?;
    Ok(json!({ "id": id.0 }))
}

fn rasterize(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.rasterize";
    let ids = targets(s, p)?;
    let mut converted = Vec::new();
    let mut skipped = Vec::new();
    for id in ids {
        let im = match s.doc()?.doc.node(id).map(|n| &n.kind) {
            Some(NodeKind::Image(im)) => (**im).clone(),
            _ => {
                skipped.push(json!({ "id": id.0, "why": "not an image" }));
                continue;
            }
        };
        if is_pixel_key(&im.key) {
            skipped.push(json!({ "id": id.0, "why": "already a pixel layer" }));
            continue;
        }
        if im.link.is_some() {
            skipped.push(json!({ "id": id.0, "why": "linked: embed it first" }));
            continue;
        }
        let surf = match surface_of(s, &im, C) {
            Ok(x) => x,
            Err(e) => {
                skipped.push(json!({ "id": id.0, "why": e.to_string() }));
                continue;
            }
        };
        let t = Target { id: Some(id), xf: im.xf, surf: Surface::new(1, 1).map_err(|e| bad(C, e.to_string()))?, key: String::new() };
        commit(s, "Make Pixel Layer", &t, surf, None)?;
        converted.push(id.0);
    }
    if converted.is_empty() && skipped.is_empty() {
        return Err(bad(C, "select a placed image first"));
    }
    Ok(json!({ "converted": converted, "skipped": skipped }))
}

fn info(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "pixel.info";
    let t = target(s, p, C, false)?;
    let key_is_pixel = t.id.and_then(|id| s.doc().ok()?.doc.node(id).and_then(|n| if let NodeKind::Image(im) = &n.kind { Some(is_pixel_key(&im.key)) } else { None })).unwrap_or(false);
    Ok(json!({
        "id": t.id.map(|i| i.0),
        "width": t.surf.width(),
        "height": t.surf.height(),
        "isPixelLayer": key_is_pixel,
        "tilesUsed": t.surf.tiles_used(),
        "selection": sel_of(s).map(|m| json!({"shape": if m.ellipse {"ellipse"} else {"rect"}, "x": m.x0, "y": m.y0, "width": m.x1 - m.x0, "height": m.y1 - m.y0})),
        "maxSide": brum_pixel::surface::MAX_SIDE,
        "maxPixels": brum_pixel::surface::MAX_PIXELS,
    }))
}
