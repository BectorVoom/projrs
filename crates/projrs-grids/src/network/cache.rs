// Upstream: PROJ/src/networkfilemanager.cpp

//! The parts of remote files that are kept.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use projrs_core::chunk_store::{ChunkStore, FileProperties};

/// The largest number of chunks in memory and in one request.
pub(super) const MAX_CHUNKS: u64 = 64;

/// Chunks and properties in memory, and in a store if there is one.
pub(super) struct ChunkCache {
    memory: Mutex<Memory>,
    store: Option<Arc<dyn ChunkStore>>,
}

struct Memory {
    chunks: Recent<(String, u64), Arc<[u8]>>,
    properties: Recent<String, FileProperties>,
}

impl ChunkCache {
    pub(super) fn new(store: Option<Arc<dyn ChunkStore>>) -> Self {
        Self {
            memory: Mutex::new(Memory {
                chunks: Recent::default(),
                properties: Recent::default(),
            }),
            store,
        }
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn chunk(&self, url: &str, number: u64) -> Option<Arc<[u8]>> {
        let key = (url.to_owned(), number);
        if let Some(chunk) = self.memory().chunks.get(&key) {
            return Some(chunk);
        }
        let chunk: Arc<[u8]> = self.store.as_ref()?.chunk(url, number)?.into();
        self.memory().chunks.insert(key, Arc::clone(&chunk));
        Some(chunk)
    }

    pub(super) fn put_chunk(&self, url: &str, number: u64, content: &[u8]) {
        let key = (url.to_owned(), number);
        self.memory().chunks.insert(key, content.into());
        if let Some(store) = &self.store {
            store.put_chunk(url, number, content);
        }
    }

    pub(super) fn properties(&self, url: &str) -> Option<FileProperties> {
        if let Some(properties) = self.memory().properties.get(url) {
            return Some(properties);
        }
        let properties = self.store.as_ref()?.properties(url)?;
        let mut memory = self.memory();
        memory.properties.insert(url.to_owned(), properties.clone());
        Some(properties)
    }

    pub(super) fn put_properties(&self, url: &str, properties: &FileProperties) {
        let mut memory = self.memory();
        memory.properties.insert(url.to_owned(), properties.clone());
        drop(memory);
        if let Some(store) = &self.store {
            store.put_properties(url, properties);
        }
    }

    /// Forgets the chunks in memory.
    pub(super) fn clear_chunks(&self) {
        self.memory().chunks = Recent::default();
    }

    /// Forgets all that is in memory.
    pub(super) fn clear(&self) {
        let mut memory = self.memory();
        memory.chunks = Recent::default();
        memory.properties = Recent::default();
    }
}

/// Keeps the [`MAX_CHUNKS`] entries that were used last.
struct Recent<K, V> {
    entries: HashMap<K, (u64, V)>,
    /// Keys by the time of their last use.
    order: BTreeMap<u64, K>,
    clock: u64,
}

impl<K, V> Default for Recent<K, V> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: BTreeMap::new(),
            clock: 0,
        }
    }
}

impl<K: Clone + Eq + Hash, V: Clone> Recent<K, V> {
    fn get<Q: Eq + Hash + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
    {
        let (last_use, value) = self.entries.get_mut(key)?;
        let key = self.order.remove(last_use)?;
        self.clock += 1;
        *last_use = self.clock;
        self.order.insert(self.clock, key);
        Some(value.clone())
    }

    fn insert(&mut self, key: K, value: V) {
        self.clock += 1;
        let before = self.entries.insert(key.clone(), (self.clock, value));
        if let Some((last_use, _)) = before {
            self.order.remove(&last_use);
        }
        self.order.insert(self.clock, key);
        while self.entries.len() as u64 > MAX_CHUNKS
            && let Some((_, oldest)) = self.order.pop_first()
        {
            self.entries.remove(&oldest);
        }
    }
}
