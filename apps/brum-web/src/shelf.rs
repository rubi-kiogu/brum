//! The web shelf ([`brum_ui_egui::shelf`]): IndexedDB, read whole into memory before the first
//! frame and written through after each change. Nothing leaves the browser.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use brum_ui_egui::shelf::Shelf;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

const DATABASE: &str = "brum";
const STORE: &str = "shelf";

#[derive(Default)]
struct Memory {
    entries: BTreeMap<String, Arc<Vec<u8>>>,
    errors: Vec<String>,
}

thread_local! {
    /// The open database (the web runs on one thread).
    static DB: RefCell<Option<web_sys::IdbDatabase>> = const { RefCell::new(None) };
}

#[derive(Default)]
pub struct WebShelf {
    memory: Arc<Mutex<Memory>>,
}

fn words(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

/// Waits for `request` to succeed → its result.
async fn done(request: &web_sys::IdbRequest) -> Result<wasm_bindgen::JsValue, String> {
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.map_err(words)?;
    request.result().map_err(words)
}

async fn open_database() -> Result<web_sys::IdbDatabase, String> {
    let factory = web_sys::window().ok_or("no window")?.indexed_db().map_err(words)?.ok_or("browser storage is turned off")?;
    let request = factory.open_with_u32(DATABASE, 1).map_err(words)?;
    let upgrading = request.clone();
    let upgrade = Closure::once_into_js(move || {
        if let Some(db) = upgrading.result().ok().and_then(|r| r.dyn_into::<web_sys::IdbDatabase>().ok())
            && let Err(e) = db.create_object_store(STORE)
        {
            log::error!("brum-web: couldn't create the shelf: {e:?}");
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    done(&request).await?.dyn_into().map_err(|_| "not a database".to_string())
}

async fn read_all(db: &web_sys::IdbDatabase) -> Result<BTreeMap<String, Arc<Vec<u8>>>, String> {
    let store = db.transaction_with_str(STORE).map_err(words)?.object_store(STORE).map_err(words)?;
    // Both requests are made before either is awaited: a transaction closes when it has none.
    let keys = store.get_all_keys().map_err(words)?;
    let values = store.get_all().map_err(words)?;
    let values_done = js_sys::Promise::new(&mut |resolve, reject| {
        values.set_onsuccess(Some(&resolve));
        values.set_onerror(Some(&reject));
    });
    let keys = js_sys::Array::from(&done(&keys).await?);
    wasm_bindgen_futures::JsFuture::from(values_done).await.map_err(words)?;
    let values = js_sys::Array::from(&values.result().map_err(words)?);
    Ok(keys
        .iter()
        .zip(values.iter())
        .filter_map(|(k, v)| Some((k.as_string()?, Arc::new(js_sys::Uint8Array::new(&v).to_vec()))))
        .collect())
}

impl WebShelf {
    /// Opens the database and reads it. Failures are told to the user at the first frame.
    pub async fn open() -> Self {
        let shelf = WebShelf::default();
        let read = async {
            let db = open_database().await?;
            let entries = read_all(&db).await?;
            DB.with(|slot| *slot.borrow_mut() = Some(db));
            Ok::<_, String>(entries)
        }
        .await;
        match read {
            Ok(entries) => shelf.memory().entries = entries,
            Err(e) => {
                log::error!("brum-web: browser storage can't be read: {e}");
                shelf.memory().errors.push("This browser won't store files, so Save lasts only until you close the tab. Download your work to keep it.".into());
            }
        }
        shelf
    }

    fn memory(&self) -> std::sync::MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes (`Some`) or removes (`None`) `key` in the database.
    fn write(&self, key: &str, bytes: Option<&[u8]>) -> Result<(), String> {
        let memory = self.memory.clone();
        let failed = move |why: &str| {
            memory.lock().unwrap_or_else(PoisonError::into_inner).errors.push(format!(
                "Couldn't save to this browser ({why}). Its storage may be full: download your work, then remove old projects."
            ));
        };
        DB.with(|slot| {
            let slot = slot.borrow();
            let db = slot.as_ref().ok_or("browser storage is turned off")?;
            let transaction = db.transaction_with_str_and_mode(STORE, web_sys::IdbTransactionMode::Readwrite).map_err(words)?;
            let aborted = transaction.clone();
            let on_abort = Closure::once_into_js(move || {
                failed(&aborted.error().map_or_else(|| "the write stopped".to_string(), |e| e.name()));
            });
            transaction.set_onabort(Some(on_abort.unchecked_ref()));
            let store = transaction.object_store(STORE).map_err(words)?;
            match bytes {
                Some(bytes) => store.put_with_key(&js_sys::Uint8Array::from(bytes), &key.into()).map_err(words)?,
                None => store.delete(&key.into()).map_err(words)?,
            };
            Ok(())
        })
    }
}

impl Shelf for WebShelf {
    fn keys(&self) -> Vec<String> {
        self.memory().entries.keys().cloned().collect()
    }
    fn get(&self, key: &str) -> Option<Arc<Vec<u8>>> {
        self.memory().entries.get(key).cloned()
    }
    fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), String> {
        let written = self.write(key, Some(&bytes));
        self.memory().entries.insert(key.to_string(), Arc::new(bytes));
        written.map_err(|e| format!("Couldn't save to this browser ({e}). Download your work to keep it."))
    }
    fn remove(&self, key: &str) {
        self.memory().entries.remove(key);
        if let Err(e) = self.write(key, None) {
            self.memory().errors.push(format!("Couldn't remove it from this browser ({e})."));
        }
    }
    fn take_error(&self) -> Option<String> {
        self.memory().errors.pop()
    }
}
