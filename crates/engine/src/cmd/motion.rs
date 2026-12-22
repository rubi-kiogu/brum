//! The Motion studio's commands: effects on objects, page lengths and transitions, a frame, and
//! the silent GIF and MP4 export. Every effect acts on the active page (artboard) only.

use std::sync::Arc;

use brum_doc::motion::{Anim, DEFAULT_SCENE, Dir, DrawMode, Ease, Effect, MAX_SCENE, Phase, Transition, TransitionKind, Use};
use brum_doc::{Document, NodeId, NodeKind};
use craft_time::Tick;
use serde_json::{Value, json};

use super::{CommandSpec, EngineError, Result, Session, bad, cmd, f64_or, has_doc, str_param, targets};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "motion.preset.add",
            "Add Motion",
            ["Motion"],
            None,
            "{effect: typewriter|draw|move|fade|slide|pop|rise|wipe|scale|spin, phase?: in|out|loop (default in), duration? seconds (default 0.8), delay? seconds into the page (an Out effect: before the page ends), ease?: smooth|snappy|bounce, dir?: left|right|up|down (Slide, Wipe), to?: [dx, dy] points (Move), speed? characters per second (Typewriter), mode?: strokes|pen (Draw), ids?|id? (default: the selection), artboard? (default: the active page)} → {applied: [ids], skipped: [{id, why}], warnings}. Acts on the objects on that page only; an object keeps one effect for each phase (adding one replaces it). Wipe, Draw (not on text) and Typewriter (text only) are applied; others are refused with the reason",
            has_doc,
            preset_add
        ),
        cmd!(
            "motion.preset.remove",
            "Remove Motion",
            ["Motion"],
            None,
            "{effect?, phase?, ids?|id? (default: the selection)} → {removed}. Removes the matching effects of those objects, all of theirs when neither effect nor phase is given",
            has_doc,
            preset_remove
        ),
        cmd!(
            "motion.scene.set",
            "Page Length",
            ["Motion"],
            None,
            "{duration: seconds (0.1 to 600), artboard? (default: the active page)} → {artboard, duration}",
            has_doc,
            scene_set
        ),
        cmd!(
            "motion.transition.set",
            "Page Transition",
            ["Motion"],
            None,
            "{kind: fade|slide|wipe|push|none, duration? seconds (default 0.6), ease?, dir?, artboard? (default: the active page)} → {artboard, kind}. The transition leads into that page from the one before it; the first page has none",
            has_doc,
            transition_set
        ),
        cmd!(
            "motion.scene.copy",
            "Apply to All Pages",
            ["Motion"],
            None,
            "{artboard? (default: the active page)} → {pages}. Gives every other page this page's length and transition. It does not copy the effects on objects",
            has_doc,
            scene_copy
        ),
        cmd!(
            "motion.fps.set",
            "Frame Rate",
            ["Motion"],
            None,
            "{fps: 1 to 60} → {fps}",
            has_doc,
            fps_set
        ),
        cmd!(
            "motion.clean",
            "Clean Up Motion",
            ["Motion"],
            None,
            "{} → {removed}. Drops the motion of objects the document no longer has",
            has_doc,
            clean
        ),
        cmd!(
            query "motion.info",
            "Motion Info",
            ["Motion"],
            None,
            "{} → {fps, total, pages: [{artboard, name, start, duration, transition}], objects: [{id, artboard, effects: [{effect, phase, start, duration, ease, dir}]}], warnings}. Times are seconds",
            has_doc,
            info
        ),
        cmd!(
            query "motion.frame",
            "Motion Frame",
            ["Motion"],
            None,
            "{t: seconds from the start, width? (default 640)} → {dataBase64: a PNG, width, height, t, page}. Draws one frame; changes nothing",
            has_doc,
            frame
        ),
        cmd!(
            query "motion.export",
            "Export Animation",
            ["Motion"],
            None,
            "{format: gif|mp4|webp|png (png: a ZIP of numbered PNG frames), width? (default 720 for a GIF or WebP, 1080 otherwise, at most 1920), fps? (default 25 for a GIF or WebP, the animation's rate for an MP4), path? (also written there, inside the write roots)} → {dataBase64, format, width, height, fps, frames, seconds, bytes, sound: false, warnings}. Silent: there is no sound track. Changes nothing in the document",
            has_doc,
            export
        ),
    ]
}

fn err(id: &str, msg: impl Into<String>) -> EngineError {
    bad(id, msg)
}

/// The page a command acts on: the one it names, else the one the view is on, else the first.
fn page(s: &Session, p: &Value, id: &str) -> Result<u32> {
    let st = s.doc()?;
    if let Some(v) = p.get("artboard").filter(|v| !v.is_null()) {
        let a = v.as_u64().ok_or_else(|| err(id, "`artboard` must be a page id"))? as u32;
        return st.doc.artboards.iter().any(|b| b.id == a).then_some(a).ok_or_else(|| err(id, format!("no page {a}")));
    }
    st.active_artboard
        .filter(|a| st.doc.artboards.iter().any(|b| b.id == *a))
        .or_else(|| st.doc.artboards.first().map(|b| b.id))
        .ok_or_else(|| err(id, "the document has no page"))
}

fn seconds(p: &Value, key: &str, default: f64, id: &str) -> Result<f64> {
    let v = f64_or(p, key, default);
    if v.is_finite() && v >= 0.0 && v <= 600.0 { Ok(v) } else { Err(err(id, format!("`{key}` must be seconds, 0 to 600"))) }
}

/// Whether the object's middle lies on page `artboard`.
fn on_page(d: &Document, node: NodeId, artboard: u32) -> std::result::Result<(), String> {
    let n = d.node(node).ok_or("not in the document")?;
    if matches!(n.kind, NodeKind::Layer { .. }) {
        return Err("a layer has no motion of its own: animate its objects".into());
    }
    let board = d.artboards.iter().find(|b| b.id == artboard).ok_or("no such page")?;
    let c = n.visual_bounds().ok_or("it has no size")?.center();
    if board.rect.contains(c) { Ok(()) } else { Err("it is on another page".into()) }
}

fn preset_add(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.preset.add";
    let effect = str_param(p, "effect").and_then(Effect::from_id).ok_or_else(|| err(ID, "`effect` must be one of typewriter, draw, move, fade, slide, pop, rise, wipe, scale, spin"))?;
    if let Some(why) = brum_motion::unsupported(effect) {
        return Err(err(ID, why));
    }
    let phase = match str_param(p, "phase") {
        None => Phase::In,
        Some(v) => Phase::from_id(v).ok_or_else(|| err(ID, "`phase` must be in, out or loop"))?,
    };
    let ease = match str_param(p, "ease") {
        None => Ease::default(),
        Some(v) => Ease::from_id(v).ok_or_else(|| err(ID, "`ease` must be smooth, snappy or bounce"))?,
    };
    let dir = match str_param(p, "dir") {
        None => Dir::default(),
        Some(v) => Dir::from_id(v).ok_or_else(|| err(ID, "`dir` must be left, right, up or down"))?,
    };
    let explicit_duration = p.get("duration").is_some_and(|v| !v.is_null());
    let duration = seconds(p, "duration", 0.8, ID)?.max(0.05);
    let delay = seconds(p, "delay", 0.0, ID)?;
    let to = match p.get("to").filter(|v| !v.is_null()) {
        None => None,
        Some(v) => {
            let a = v.as_array().filter(|a| a.len() == 2).and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?]));
            Some(a.filter(|a| a.iter().all(|n| n.is_finite())).ok_or_else(|| err(ID, "`to` must be [dx, dy] in points"))?)
        }
    };
    if effect == Effect::Move && to.is_none() {
        return Err(err(ID, "Move needs `to`: where the object ends up, as [dx, dy] from where it is"));
    }
    let artboard = page(s, p, ID)?;
    let ids = targets(s, p)?;
    if ids.is_empty() {
        return Err(err(ID, "nothing selected"));
    }
    let scene = s.doc()?.doc.motion.scene(artboard).map_or(DEFAULT_SCENE, |sc| sc.duration);
    let start = match phase {
        Phase::Out => (scene.seconds() - duration - delay).max(0.0),
        _ => delay,
    };
    let mut skipped = Vec::new();
    let mut ok = Vec::new();
    {
        let d = &s.doc()?.doc;
        for id in ids {
            let text_only = effect == Effect::Typewriter && !d.node(id).is_some_and(|n| matches!(n.kind, brum_doc::NodeKind::Text(_)));
            let draw_text = effect == Effect::Draw && d.node(id).is_some_and(|n| matches!(n.kind, brum_doc::NodeKind::Text(_)));
            match on_page(d, id, artboard) {
                Ok(()) if draw_text => skipped.push(json!({ "id": id.0, "why": "Draw works on shapes and lines, not text" })),
                Ok(()) if text_only => skipped.push(json!({ "id": id.0, "why": "Typewriter works on text only" })),
                Ok(()) => ok.push(id),
                Err(why) => skipped.push(json!({ "id": id.0, "why": why })),
            }
        }
    }
    if ok.is_empty() {
        return Err(err(ID, format!("no object on this page to animate ({})", skipped.first().and_then(|v| v["why"].as_str()).unwrap_or("none given"))));
    }
    let mut u = Use::new(effect, phase, Tick::from_seconds_f64(start), Tick::from_seconds_f64(duration));
    u.ease = ease;
    u.dir = dir;
    u.to = to;
    let mut warnings = Vec::new();
    if effect == Effect::Draw {
        let pen = str_param(p, "mode") == Some("pen");
        u.mode = if pen { DrawMode::Pen } else { DrawMode::Strokes };
        warnings.push("Draw shows the lines only; fills appear when the drawing is done");
    }
    if let Some(v) = p.get("speed").and_then(Value::as_f64) {
        u.speed = v.clamp(1.0, 200.0);
    }
    let applied: Vec<u64> = ok.iter().map(|i| i.0).collect();
    s.edit("Add Motion", |d, _| {
        for id in &ok {
            let chars = match d.node(*id).map(|n| &n.kind) {
                Some(brum_doc::NodeKind::Text(t)) => t.runs.iter().map(|r| r.text.chars().count()).sum::<usize>(),
                _ => 0,
            };
            let anim = d.motion.anims.entry(*id).or_insert_with(|| Arc::new(Anim { scene: artboard, uses: Vec::new() }));
            let a = Arc::make_mut(anim);
            a.scene = artboard;
            // One effect for each phase; Move is its own slot.
            a.uses.retain(|x| if effect == Effect::Move { x.effect != Effect::Move } else { x.effect == Effect::Move || x.phase != phase });
            let mut u = u.clone();
            if effect == Effect::Typewriter && !explicit_duration {
                // As long as the text takes to type at the chosen speed.
                u.duration = Tick::from_seconds_f64((chars as f64 / u.speed.max(1.0)).max(0.3));
            }
            a.uses.push(u);
        }
        Ok(())
    })?;
    Ok(json!({ "applied": applied, "skipped": skipped, "warnings": warnings }))
}

fn preset_remove(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.preset.remove";
    let effect = match str_param(p, "effect") {
        None => None,
        Some(v) => Some(Effect::from_id(v).ok_or_else(|| err(ID, "unknown `effect`"))?),
    };
    let phase = match str_param(p, "phase") {
        None => None,
        Some(v) => Some(Phase::from_id(v).ok_or_else(|| err(ID, "`phase` must be in, out or loop"))?),
    };
    let ids = targets(s, p)?;
    let mut removed = 0usize;
    s.edit("Remove Motion", |d, _| {
        for id in &ids {
            let Some(arc) = d.motion.anims.get_mut(id) else { continue };
            let a = Arc::make_mut(arc);
            let before = a.uses.len();
            a.uses.retain(|u| !(effect.is_none_or(|e| e == u.effect) && phase.is_none_or(|ph| ph == u.phase)));
            removed += before - a.uses.len();
            if a.uses.is_empty() {
                d.motion.anims.remove(id);
            }
        }
        Ok(())
    })?;
    Ok(json!({ "removed": removed }))
}

fn scene_set(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.scene.set";
    let secs = p.get("duration").and_then(Value::as_f64).ok_or_else(|| err(ID, "missing number `duration`"))?;
    if !(0.1..=MAX_SCENE.seconds()).contains(&secs) {
        return Err(err(ID, "`duration` must be 0.1 to 600 seconds"));
    }
    let artboard = page(s, p, ID)?;
    s.edit("Page Length", |d, _| {
        d.motion.scene_mut(artboard).duration = Tick::from_seconds_f64(secs);
        Ok(())
    })?;
    Ok(json!({ "artboard": artboard, "duration": secs }))
}

fn transition_of(p: &Value, id: &str) -> Result<Option<Transition>> {
    let kind = str_param(p, "kind").ok_or_else(|| err(id, "missing `kind`: fade, slide, wipe, push or none"))?;
    if kind.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    let kind = TransitionKind::from_id(kind).ok_or_else(|| err(id, "`kind` must be fade, slide, wipe, push or none"))?;
    let ease = match str_param(p, "ease") {
        None => Ease::default(),
        Some(v) => Ease::from_id(v).ok_or_else(|| err(id, "`ease` must be smooth, snappy or bounce"))?,
    };
    let dir = match str_param(p, "dir") {
        None => Dir::default(),
        Some(v) => Dir::from_id(v).ok_or_else(|| err(id, "`dir` must be left, right, up or down"))?,
    };
    let secs = seconds(p, "duration", 0.6, id)?.max(0.05);
    Ok(Some(Transition { kind, duration: Tick::from_seconds_f64(secs), ease, dir }))
}

fn transition_set(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.transition.set";
    let t = transition_of(p, ID)?;
    let artboard = page(s, p, ID)?;
    if t.is_some() && s.doc()?.doc.artboards.first().is_some_and(|b| b.id == artboard) {
        return Err(err(ID, "the first page has no page before it to change from"));
    }
    s.edit("Page Transition", |d, _| {
        d.motion.scene_mut(artboard).transition_in = t;
        Ok(())
    })?;
    Ok(json!({ "artboard": artboard, "kind": t.map_or("none", |t| t.kind.id()) }))
}

fn scene_copy(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.scene.copy";
    let from = page(s, p, ID)?;
    let (dur, tr, ids) = {
        let d = &s.doc()?.doc;
        let sc = d.motion.scene(from);
        (sc.map_or(DEFAULT_SCENE, |x| x.duration), sc.and_then(|x| x.transition_in), d.artboards.iter().map(|b| b.id).collect::<Vec<_>>())
    };
    let first = ids.first().copied();
    s.edit("Apply to All Pages", |d, _| {
        for id in &ids {
            let sc = d.motion.scene_mut(*id);
            sc.duration = dur;
            sc.transition_in = if Some(*id) == first { None } else { tr };
        }
        Ok(())
    })?;
    Ok(json!({ "pages": ids.len() }))
}

fn fps_set(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.fps.set";
    let fps = p.get("fps").and_then(Value::as_u64).filter(|f| (1..=60).contains(f)).ok_or_else(|| err(ID, "`fps` must be a whole number, 1 to 60"))? as u32;
    s.edit("Frame Rate", |d, _| {
        d.motion.fps = fps;
        Ok(())
    })?;
    Ok(json!({ "fps": fps }))
}

fn clean(s: &mut Session, _: &Value) -> Result<Value> {
    let mut removed = 0usize;
    s.edit("Clean Up Motion", |d, _| {
        let gone: Vec<NodeId> = d.motion.anims.keys().copied().filter(|id| d.node(*id).is_none()).collect();
        removed = gone.len();
        for id in gone {
            d.motion.anims.remove(&id);
        }
        Ok(())
    })?;
    Ok(json!({ "removed": removed }))
}

fn info(s: &mut Session, _: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let lay = brum_motion::layout(d);
    let pages: Vec<Value> = lay
        .entries
        .iter()
        .map(|e| {
            let name = d.artboards.iter().find(|b| b.id == e.artboard).map(|b| b.name.clone()).unwrap_or_default();
            json!({
                "artboard": e.artboard, "name": name, "start": e.start.seconds(), "duration": e.duration.seconds(),
                "transition": e.transition.map(|t| json!({"kind": t.kind.id(), "duration": t.duration.seconds(), "ease": t.ease.id(), "dir": t.dir.id()})),
            })
        })
        .collect();
    let objects: Vec<Value> = d
        .motion
        .anims
        .iter()
        .map(|(id, a)| {
            let effects: Vec<Value> = a
                .uses
                .iter()
                .map(|u| json!({"effect": u.effect.id(), "phase": u.phase.id(), "start": u.start.seconds(), "duration": u.duration.seconds(), "ease": u.ease.id(), "dir": u.dir.id(), "to": u.to}))
                .collect();
            json!({ "id": id.0, "artboard": a.scene, "present": d.node(*id).is_some(), "effects": effects })
        })
        .collect();
    Ok(json!({ "fps": d.motion.fps, "total": lay.total.seconds(), "pages": pages, "objects": objects, "warnings": brum_motion::warnings(d) }))
}

fn png(f: &brum_motion::Frame) -> Result<Vec<u8>> {
    let img = craft_image_codecs::Image::from_raw(f.width, f.height, craft_image_codecs::ChannelLayout::Rgba, craft_image_codecs::SampleType::U8, f.rgba.clone())
        .map_err(|e| EngineError::Other(e.to_string()))?;
    craft_image_codecs::encode(&img, craft_image_codecs::Format::Png, &craft_image_codecs::EncodeOptions::default()).map_err(|e| EngineError::Other(e.to_string()))
}

fn frame(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.frame";
    let t = f64_or(p, "t", 0.0);
    if !t.is_finite() || t < 0.0 {
        return Err(err(ID, "`t` must be seconds from the start"));
    }
    let d = &s.doc()?.doc;
    let (w, h) = brum_motion::export_size(d, p.get("width").and_then(Value::as_u64).unwrap_or(640).min(1920) as u32);
    let lay = brum_motion::layout(d);
    let at = Tick::from_seconds_f64(t);
    let page = lay.locate(at).map(|(i, _)| lay.entries[i].artboard);
    let mut r = brum_render::Renderer::new();
    let f = brum_motion::frame_at(&mut r, d, &lay, at, w, h);
    Ok(json!({ "dataBase64": brum_format::base64_encode(&png(&f)?), "width": f.width, "height": f.height, "t": t, "page": page }))
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "motion.export";
    let format = str_param(p, "format").and_then(brum_motion::ExportFormat::from_id).ok_or_else(|| err(ID, "`format` must be gif, mp4, webp or png (a ZIP of PNG frames); WebM is not built yet"))?;
    let opts = brum_motion::ExportOptions {
        format,
        width: p.get("width").and_then(Value::as_u64).map(|w| w.min(1920) as u32),
        fps: p.get("fps").and_then(Value::as_u64).map(|f| f.clamp(1, 60) as u32),
    };
    if let Some(path) = str_param(p, "path") {
        crate::file_access::check_write(path).map_err(|e| err(ID, e))?;
    }
    let d = s.doc()?.doc.clone();
    let rep = brum_motion::export(&d, opts, &mut |_, _| true).map_err(|e| EngineError::Other(e.to_string()))?;
    if let Some(path) = str_param(p, "path") {
        std::fs::write(path, &rep.bytes).map_err(|e| EngineError::Other(format!("couldn't write {path}: {e}")))?;
    }
    Ok(json!({
        "dataBase64": brum_format::base64_encode(&rep.bytes), "format": format.id(), "width": rep.width, "height": rep.height, "fps": rep.fps,
        "frames": rep.frames, "seconds": rep.seconds, "bytes": rep.bytes.len(), "sound": false, "warnings": rep.warnings,
    }))
}
