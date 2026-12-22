//! The shelf: what Brum keeps on this device with no backend: saved projects with their pictures,
//! the user's libraries (swatches, brushes, symbols, graphic styles) and, on the web, the
//! preferences. The web host keeps it in IndexedDB; the desktop in a folder.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::BrumApp;

/// Named byte entries on this device. Writes may finish later: [`Shelf::take_error`] reports the
/// ones that failed.
pub trait Shelf: Send + Sync {
    fn keys(&self) -> Vec<String>;
    fn get(&self, key: &str) -> Option<Arc<Vec<u8>>>;
    fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), String>;
    fn remove(&self, key: &str);
    /// The next write that failed since the last call, in words for the user.
    fn take_error(&self) -> Option<String>;
}

/// The preferences entry (the web only; the desktop has its own settings file).
const STATE_KEY: &str = "state.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Seconds since 1970.
    pub updated: i64,
    pub studio: String,
}

/// The kinds of saved library, with the commands that save, load, read and add each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Swatches,
    Brushes,
    Symbols,
    Styles,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Swatches, Kind::Brushes, Kind::Symbols, Kind::Styles];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Swatches => "Swatches",
            Kind::Brushes => "Brushes",
            Kind::Symbols => "Symbols",
            Kind::Styles => "Graphic styles",
        }
    }

    fn dir(self) -> &'static str {
        match self {
            Kind::Swatches => "swatches",
            Kind::Brushes => "brushes",
            Kind::Symbols => "symbols",
            Kind::Styles => "styles",
        }
    }

    /// (save, load, get, add) command ids and the file extension.
    fn commands(self) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
        match self {
            Kind::Swatches => ("swatch.library.save", "swatch.library.load", "swatch.library.get", "swatch.library.add", "brumswatches"),
            Kind::Brushes => ("brush.saveLibrary", "brush.loadLibrary", "brush.library", "brush.addFromLibrary", "brum"),
            Kind::Symbols => ("symbol.saveLibrary", "symbol.loadLibrary", "symbol.library", "symbol.addFromLibrary", "brum"),
            Kind::Styles => ("graphicStyle.saveLibrary", "graphicStyle.loadLibrary", "graphicStyle.library", "graphicStyle.addFromLibrary", "brumstyles"),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedLibrary {
    pub id: String,
    pub name: String,
    pub updated: i64,
    /// How many items it holds.
    pub count: usize,
    /// Item names, a few of them.
    pub items: Vec<String>,
    /// Colours as `#rrggbb`, a few of them.
    pub colors: Vec<String>,
}

pub fn now() -> i64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

fn shelf(app: &BrumApp) -> Result<Arc<dyn Shelf>, String> {
    app.services.shelf.clone().ok_or_else(|| "this build cannot keep files on this device".to_string())
}

fn read_json<T: serde::de::DeserializeOwned>(s: &dyn Shelf, key: &str) -> Option<T> {
    serde_json::from_slice(&s.get(key)?).ok()
}

fn put_json<T: Serialize>(s: &dyn Shelf, key: &str, v: &T) -> Result<(), String> {
    s.put(key, serde_json::to_vec(v).map_err(|e| e.to_string())?)
}

/// The saved projects, newest first.
pub fn projects(app: &BrumApp) -> Vec<Project> {
    let Ok(s) = shelf(app) else { return Vec::new() };
    let mut out: Vec<Project> = s.keys().iter().filter(|k| k.starts_with("p/") && k.ends_with("/meta")).filter_map(|k| read_json(s.as_ref(), k)).collect();
    out.sort_by(|a, b| b.updated.cmp(&a.updated).then(a.name.cmp(&b.name)));
    out
}

pub fn thumbnail(app: &BrumApp, id: &str) -> Option<Arc<Vec<u8>>> {
    shelf(app).ok()?.get(&format!("p/{id}/thumb"))
}

fn decode_b64(v: &Value, key: &str) -> Option<Vec<u8>> {
    brum_format::base64_decode(v.get(key)?.as_str()?)
}

/// A picture of the active document's first artboard, about `side` pixels on the longer side.
fn render_thumbnail(session: &mut brum_engine::Session, side: f64) -> Option<Vec<u8>> {
    let rect = session.active()?.doc.artboards.first()?.rect;
    let longest = rect.width().max(rect.height()).max(1.0);
    let scale = (side / longest).clamp(0.02, 4.0);
    let out = session.execute("document.serialize", &json!({ "format": "png", "scale": scale })).ok()?;
    decode_b64(&out, "dataBase64")
}

fn without_extension(name: &str) -> &str {
    name.strip_suffix(".brum").unwrap_or(name)
}

/// Renames the open document, and its saved project when it has one.
pub fn rename_open(app: &mut BrumApp, name: &str) -> Result<(), String> {
    app.run("document.rename", json!({ "name": name }))?;
    let uid = app.session.active().map(|d| d.uid);
    if let Some(id) = uid.and_then(|uid| app.shelved.get(&uid).cloned()) {
        rename_project(app, &id, name)?;
    }
    Ok(())
}

/// Saves the active document on this device, as a new project or over the one it came from.
pub fn save_project(app: &mut BrumApp) -> Result<Value, String> {
    let s = shelf(app)?;
    let (uid, title) = app.session.active().map(|d| (d.uid, d.title())).ok_or("open a document first")?;
    let out = app.session.execute("document.serialize", &json!({ "format": "brum" })).map_err(|e| e.to_string())?;
    let bytes = decode_b64(&out, "dataBase64").ok_or("the document could not be written")?;
    let id = app.shelved.get(&uid).cloned().unwrap_or_else(|| format!("{}-{uid}", now()));
    let old: Option<Project> = read_json(s.as_ref(), &format!("p/{id}/meta"));
    // The first save of a document nobody has named yet opens its name for typing.
    let unnamed = old.is_none() && title.starts_with("Untitled");
    let name = old.map_or_else(|| without_extension(&title).to_string(), |p| p.name);
    s.put(&format!("p/{id}/doc"), bytes)?;
    if let Some(png) = render_thumbnail(&mut app.session, 360.0) {
        s.put(&format!("p/{id}/thumb"), png)?;
    }
    let meta = Project { id: id.clone(), name: name.clone(), updated: now(), studio: app.ui.studio.id().to_string() };
    put_json(s.as_ref(), &format!("p/{id}/meta"), &meta)?;
    app.shelved.insert(uid, id.clone());
    if let Some(st) = app.session.active_mut() {
        st.mark_saved();
    }
    app.status(format!("Saved “{name}” on this device"));
    if unnamed {
        app.ui.blocks.renaming = Some(name.clone());
    }
    Ok(json!({ "id": id, "name": name }))
}

pub fn open_project(app: &mut BrumApp, id: &str) -> Result<Value, String> {
    let s = shelf(app)?;
    let meta: Project = read_json(s.as_ref(), &format!("p/{id}/meta")).ok_or("that project is no longer on this device")?;
    // Already open: show its tab.
    let open = app.shelved.iter().find(|(_, p)| p.as_str() == id).map(|(uid, _)| *uid);
    if let Some(index) = open.and_then(|uid| app.session.documents().iter().position(|d| d.uid == uid)) {
        app.run("document.activate", json!({ "index": index }))?;
        app.ui.home = None;
        return Ok(json!({ "id": id }));
    }
    let bytes = s.get(&format!("p/{id}/doc")).ok_or("the project's file is missing")?;
    crate::io::open_bytes(app, &format!("{}.brum", meta.name), &bytes, None)?;
    if let Some(st) = app.session.active_mut() {
        st.mark_saved();
        app.shelved.insert(st.uid, id.to_string());
    }
    if let Some(studio) = crate::studio::Studio::from_id(&meta.studio) {
        crate::studio::switch(app, studio)?;
        // Selection isn't saved: without one, the next brush stroke would start a new layer.
        if studio == crate::studio::Studio::Pixel {
            select_paint_layer(app)?;
        }
    }
    app.ui.home = None;
    Ok(json!({ "id": id, "name": meta.name }))
}

/// Selects the topmost layer that can be painted on, if there is one.
fn select_paint_layer(app: &mut BrumApp) -> Result<(), String> {
    fn find(node: &Value) -> Option<u64> {
        let open = node["visible"].as_bool() != Some(false) && node["locked"].as_bool() != Some(true);
        if open && node["kind"] == "Image" {
            return node["id"].as_u64();
        }
        node["children"].as_array().filter(|_| open).and_then(|c| c.iter().rev().find_map(find))
    }
    let listed = app.session.execute("document.inspect", &json!({})).map_err(|e| e.to_string())?;
    if let Some(id) = listed["layers"].as_array().and_then(|l| l.iter().rev().find_map(find)) {
        app.run("select.set", json!({ "ids": [id] }))?;
    }
    Ok(())
}

pub fn rename_project(app: &mut BrumApp, id: &str, name: &str) -> Result<(), String> {
    let s = shelf(app)?;
    let name = name.trim();
    if name.is_empty() {
        return Err("a project needs a name".into());
    }
    let key = format!("p/{id}/meta");
    let mut meta: Project = read_json(s.as_ref(), &key).ok_or("that project is no longer on this device")?;
    meta.name = name.to_string();
    put_json(s.as_ref(), &key, &meta)
}

pub fn remove_project(app: &mut BrumApp, id: &str) -> Result<(), String> {
    let s = shelf(app)?;
    for part in ["meta", "doc", "thumb"] {
        s.remove(&format!("p/{id}/{part}"));
    }
    app.shelved.retain(|_, p| p != id);
    Ok(())
}

/// Downloads a project's file (the web), or writes it where the host writes files.
pub fn download_project(app: &mut BrumApp, id: &str) -> Result<(), String> {
    let s = shelf(app)?;
    let meta: Project = read_json(s.as_ref(), &format!("p/{id}/meta")).ok_or("that project is no longer on this device")?;
    let bytes = s.get(&format!("p/{id}/doc")).ok_or("the project's file is missing")?;
    let download = app.services.download.as_mut().ok_or("downloads are for the web build; use Save As")?;
    download(&format!("{}.brum", meta.name), &bytes)
}

pub fn libraries(app: &BrumApp, kind: Kind) -> Vec<SavedLibrary> {
    let Ok(s) = shelf(app) else { return Vec::new() };
    let prefix = format!("lib/{}/", kind.dir());
    let mut out: Vec<SavedLibrary> =
        s.keys().iter().filter(|k| k.starts_with(&prefix) && k.ends_with("/meta")).filter_map(|k| read_json(s.as_ref(), k)).collect();
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    out
}

/// Keeps the active document's swatches, brushes, symbols or styles as a library on this device.
pub fn keep_library(app: &mut BrumApp, kind: Kind) -> Result<Value, String> {
    let s = shelf(app)?;
    let title = app.session.active().map(|d| d.title()).ok_or("open a document first")?;
    let name = without_extension(&title).to_string();
    let (save, load, get, _, ext) = kind.commands();
    let out = app.session.execute(save, &json!({ "name": name })).map_err(|e| e.to_string())?;
    let count = out.get("count").and_then(Value::as_u64).map_or(0, |n| usize::try_from(n).unwrap_or(0));
    if count == 0 {
        return Err(format!("this document has no {} to keep", kind.label().to_lowercase()));
    }
    let bytes = decode_b64(&out, "dataBase64")
        .or_else(|| out.get("data").and_then(Value::as_str).map(|t| t.as_bytes().to_vec()))
        .ok_or("the library could not be written")?;
    // Read it back for the names and colours its card shows.
    let loaded = app
        .session
        .execute(load, &json!({ "name": format!("{name}.{ext}"), "dataBase64": brum_format::base64_encode(&bytes) }))
        .map_err(|e| e.to_string())?;
    let lib_id = loaded.get("library").cloned().unwrap_or(Value::Null);
    let listed = app.session.execute(get, &json!({ "library": lib_id })).unwrap_or(Value::Null);
    let mut items = Vec::new();
    let mut colors = Vec::new();
    collect(&listed, &mut items, &mut colors);
    let id = format!("{}-{}", now(), name.replace('/', "-"));
    s.put(&format!("lib/{}/{id}/file", kind.dir()), bytes)?;
    let meta = SavedLibrary { id: id.clone(), name: name.clone(), updated: now(), count, items, colors };
    put_json(s.as_ref(), &format!("lib/{}/{id}/meta", kind.dir()), &meta)?;
    app.status(format!("Kept {count} {} from “{name}”", kind.label().to_lowercase()));
    Ok(json!({ "id": id }))
}

/// Item names and `#rrggbb` colours found anywhere in a library listing.
fn collect(v: &Value, names: &mut Vec<String>, colors: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                match v {
                    Value::String(t) if k == "name" && names.len() < 12 && map.len() > 1 => names.push(t.clone()),
                    Value::String(t) if t.len() == 7 && t.starts_with('#') && colors.len() < 12 => colors.push(t.clone()),
                    _ if k != "id" && k != "category" => collect(v, names, colors),
                    _ => {}
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|v| collect(v, names, colors)),
        _ => {}
    }
}

/// Copies a kept library into the active document (a new one when none is open).
pub fn use_library(app: &mut BrumApp, kind: Kind, id: &str) -> Result<(), String> {
    let s = shelf(app)?;
    let meta: SavedLibrary = read_json(s.as_ref(), &format!("lib/{}/{id}/meta", kind.dir())).ok_or("that library is no longer here")?;
    let bytes = s.get(&format!("lib/{}/{id}/file", kind.dir())).ok_or("the library's file is missing")?;
    if app.session.active().is_none() {
        app.run("file.new", json!({ "preset": "Letter" }))?;
    }
    let (_, load, _, add, ext) = kind.commands();
    let loaded = app
        .session
        .execute(load, &json!({ "name": format!("{}.{ext}", meta.name), "dataBase64": brum_format::base64_encode(&bytes) }))
        .map_err(|e| e.to_string())?;
    let lib_id = loaded.get("library").cloned().ok_or("the library did not load")?;
    app.session.execute(add, &json!({ "library": lib_id })).map_err(|e| e.to_string())?;
    app.ui.home = None;
    app.status(format!("Added “{}” to this document", meta.name));
    Ok(())
}

pub fn remove_library(app: &mut BrumApp, kind: Kind, id: &str) {
    if let Ok(s) = shelf(app) {
        s.remove(&format!("lib/{}/{id}/meta", kind.dir()));
        s.remove(&format!("lib/{}/{id}/file", kind.dir()));
    }
}

/// The web's preferences: the interface state with the engine preferences.
pub fn saved_state(app: &BrumApp) -> Option<Vec<u8>> {
    serde_json::to_vec(&crate::settings::from_app(app)).ok()
}

pub fn keep_state(app: &BrumApp, bytes: Vec<u8>) -> Result<(), String> {
    shelf(app)?.put(STATE_KEY, bytes)
}

/// Restores what [`keep_state`] kept (at startup). Unreadable preferences are ignored.
pub fn restore_state(app: &mut BrumApp) {
    let Some(bytes) = app.services.shelf.as_ref().and_then(|s| s.get(STATE_KEY)) else { return };
    let Some(ui) = serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| v.get("ui").cloned()) else { return };
    let Some((saved, _)) = serde_json::to_vec(&ui).ok().and_then(|b| crate::settings::parse_legacy(&b).ok()) else { return };
    app.ui = saved.ui.sanitized();
    crate::prefs_dialog::restore(app);
    crate::workspaces::sync_units(app);
}

/// `app.project.*` and `app.library.*`, so the automation interface does what Home does.
pub(crate) fn command(app: &mut BrumApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let text = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let kind = || Kind::ALL.into_iter().find(|k| k.dir() == text("kind")).ok_or_else(|| "kind must be swatches, brushes, symbols or styles".to_string());
    Some(match id {
        "app.project.save" => save_project(app),
        "app.project.list" => Ok(json!(projects(app))),
        "app.project.open" => open_project(app, &text("id")),
        "app.project.rename" => rename_project(app, &text("id"), &text("name")).map(|()| Value::Null),
        "app.project.remove" => remove_project(app, &text("id")).map(|()| Value::Null),
        "app.project.download" => download_project(app, &text("id")).map(|()| Value::Null),
        "app.library.list" => kind().map(|k| json!(libraries(app, k))),
        "app.library.keep" => kind().and_then(|k| keep_library(app, k)),
        "app.library.use" => kind().and_then(|k| use_library(app, k, &text("id"))).map(|()| Value::Null),
        "app.library.remove" => kind().map(|k| {
            remove_library(app, k, &text("id"));
            Value::Null
        }),
        _ => return None,
    })
}

/// The desktop's shelf: one file per entry in a folder.
#[cfg(not(target_arch = "wasm32"))]
pub struct FolderShelf {
    dir: std::path::PathBuf,
    error: std::sync::Mutex<Option<String>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl FolderShelf {
    pub fn new(dir: std::path::PathBuf) -> Self {
        Self { dir, error: Default::default() }
    }

    fn path(&self, key: &str) -> std::path::PathBuf {
        self.dir.join(key.replace('%', "%25").replace('/', "%2F"))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Shelf for FolderShelf {
    fn keys(&self) -> Vec<String> {
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        dir.flatten().map(|e| e.file_name().to_string_lossy().replace("%2F", "/").replace("%25", "%")).collect()
    }
    fn get(&self, key: &str) -> Option<Arc<Vec<u8>>> {
        std::fs::read(self.path(key)).ok().map(Arc::new)
    }
    fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).and_then(|()| std::fs::write(self.path(key), bytes)).map_err(|e| format!("Couldn't save on this device: {e}"))
    }
    fn remove(&self, key: &str) {
        if let Err(e) = std::fs::remove_file(self.path(key))
            && e.kind() != std::io::ErrorKind::NotFound
            && let Ok(mut slot) = self.error.lock()
        {
            *slot = Some(format!("Couldn't remove a saved file: {e}"));
        }
    }
    fn take_error(&self) -> Option<String> {
        self.error.lock().ok()?.take()
    }
}
