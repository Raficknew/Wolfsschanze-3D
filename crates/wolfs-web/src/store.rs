//! `localStorage` as a [`Store`] (the browser half of `src/platform/storage.ts`). Wrapped in
//! `wolfs_game::store::FallbackStore`, it falls back to memory for good after the first failure, so blocked storage,
//! a full quota or revoked permission never break the game. Same keys as the TypeScript build, so saves and options
//! written by it keep working.

use wolfs_game::store::{FallbackStore, Store, StoreError};

/// The page's `localStorage`.
pub struct LocalStore {
    storage: web_sys::Storage,
}

impl Store for LocalStore {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        self.storage.get_item(key).map_err(|_| StoreError)
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.storage.set_item(key, value).map_err(|_| StoreError)
    }
}

/// The browser store: localStorage where the page may use it (reading `window.localStorage` itself can throw), memory
/// otherwise and after the first failure.
pub fn browser_store() -> FallbackStore<LocalStore> {
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
    FallbackStore::new(storage.map(|storage| LocalStore { storage }))
}
