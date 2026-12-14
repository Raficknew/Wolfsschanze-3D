//! A string key-value store: the only way game code touches persistent storage (port of `src/platform/storage.ts`).

use std::collections::HashMap;

/// The store refused a read or a write (blocked storage, quota, revoked permission).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreError;

/// A key-value store that may fail. Game code treats a failure like a missing value (reads) or ignores it (writes).
pub trait Store {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError>;
    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError>;
}

/// A store that lives as long as the page (tests, dev sessions, the fallback of `FallbackStore`). Never fails.
#[derive(Clone, Debug, Default)]
pub struct MemoryStore {
    data: HashMap<String, String>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Store for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self.data.get(key).cloned())
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.data.insert(key.to_string(), value.to_string());
        Ok(())
    }
}

/// Wraps a store that may fail (localStorage) the way `browserStore()` does: where the backend is missing, or as soon
/// as a read or a write fails, the store keeps working from memory for the rest of its life, so a value just written
/// is always the one read back. Never fails itself.
#[derive(Debug)]
pub struct FallbackStore<S: Store> {
    backend: Option<S>,
    mem: MemoryStore,
    /// A read failed through `&self`: the backend is dropped at the next write.
    broken: std::cell::Cell<bool>,
}

impl<S: Store> FallbackStore<S> {
    /// `backend` None: storage is unavailable, memory only.
    pub fn new(backend: Option<S>) -> Self {
        Self { backend, mem: MemoryStore::new(), broken: std::cell::Cell::new(false) }
    }

    fn live(&self) -> Option<&S> {
        if self.broken.get() { None } else { self.backend.as_ref() }
    }
}

impl<S: Store> Store for FallbackStore<S> {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        if let Some(b) = self.live() {
            match b.get(key) {
                Ok(v) => return Ok(v),
                Err(_) => self.broken.set(true),
            }
        }
        self.mem.get(key)
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        let _ = self.mem.set(key, value);
        if self.broken.get() {
            self.backend = None;
        }
        if let Some(b) = self.backend.as_mut()
            && b.set(key, value).is_err()
        {
            self.backend = None;
        }
        Ok(())
    }
}
