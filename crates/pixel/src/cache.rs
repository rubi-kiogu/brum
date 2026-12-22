//! The surfaces of the pixel layers a session has open, found by the key of their image in the document.
//! A key never changes its pixels (each edit makes a new key), so an entry is always the right one, and
//! undo finds the older surface still here. Tiles are shared between entries, so many cost little.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use crate::Surface;

const KEEP: usize = 64;

struct Store {
    tick: u64,
    map: HashMap<String, (u64, Arc<Surface>)>,
}

fn store() -> &'static Mutex<Store> {
    static STORE: std::sync::OnceLock<Mutex<Store>> = std::sync::OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Store { tick: 0, map: HashMap::new() }))
}

pub fn get(key: &str) -> Option<Arc<Surface>> {
    let mut st = store().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    st.tick += 1;
    let t = st.tick;
    st.map.get_mut(key).map(|e| {
        e.0 = t;
        e.1.clone()
    })
}

pub fn put(key: &str, s: Arc<Surface>) {
    let mut st = store().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    st.tick += 1;
    let t = st.tick;
    st.map.insert(key.to_string(), (t, s));
    while st.map.len() > KEEP {
        let Some(old) = st.map.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone()) else { break };
        st.map.remove(&old);
    }
}
