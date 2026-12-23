//! The parts of grid files that stay in memory.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Limit of a cache if nothing else is set.
pub const DEFAULT_CACHE_BYTES: u64 = 256 * 1024 * 1024;

/// Bytes that are counted for the bookkeeping of one block.
const BLOCK_OVERHEAD: u64 = 128;

/// Identifies a block.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BlockKey {
    /// The number from [`BlockCache::next_file`].
    pub file: u64,
    /// Number of the grid in the file.
    pub grid: u32,
    /// Number of the block in the grid.
    pub block: u64,
}

/// Keeps the blocks that were used last, up to a number of bytes.
///
/// All grids of a context share one cache, so the limit counts for all of them.
/// Threads can load different blocks at the same time.
pub struct BlockCache {
    limit: u64,
    next_file: AtomicU64,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    blocks: HashMap<BlockKey, Entry>,
    /// Keys by the time of their last use.
    order: BTreeMap<u64, BlockKey>,
    clock: u64,
    bytes: u64,
}

struct Entry {
    content: Arc<[u8]>,
    last_use: u64,
}

impl BlockCache {
    /// Creates a cache for this number of bytes. With 0, nothing is kept.
    #[must_use]
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            next_file: AtomicU64::new(0),
            state: Mutex::new(State::default()),
        }
    }

    /// A number for a file that was just opened. It is never used again, so a file
    /// that is opened again does not see old blocks.
    pub fn next_file(&self) -> u64 {
        self.next_file.fetch_add(1, Ordering::Relaxed)
    }

    /// The bytes in use, with the bookkeeping.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.state().bytes
    }

    /// The largest number of bytes.
    #[must_use]
    pub const fn limit(&self) -> u64 {
        self.limit
    }

    /// Forgets all blocks.
    pub fn clear(&self) {
        let mut state = self.state();
        state.blocks.clear();
        state.order.clear();
        state.bytes = 0;
    }

    /// Returns a block, and loads it if it is not there.
    ///
    /// # Errors
    /// Returns the error of `load`. Nothing is kept then.
    pub fn get_or_load<E>(
        &self,
        key: BlockKey,
        load: impl FnOnce() -> Result<Vec<u8>, E>,
    ) -> Result<Arc<[u8]>, E> {
        if let Some(content) = self.state().touch(key) {
            return Ok(content);
        }
        // Without the lock, so that a slow file does not stop other threads. Two of
        // them can load the same block; the second one replaces the first.
        let content: Arc<[u8]> = load()?.into();
        self.state().insert(key, Arc::clone(&content), self.limit);
        Ok(content)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for BlockCache {
    fn default() -> Self {
        Self::new(DEFAULT_CACHE_BYTES)
    }
}

impl fmt::Debug for BlockCache {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BlockCache")
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}

impl State {
    fn touch(&mut self, key: BlockKey) -> Option<Arc<[u8]>> {
        let entry = self.blocks.get_mut(&key)?;
        self.order.remove(&entry.last_use);
        self.clock += 1;
        entry.last_use = self.clock;
        self.order.insert(self.clock, key);
        Some(Arc::clone(&entry.content))
    }

    fn insert(&mut self, key: BlockKey, content: Arc<[u8]>, limit: u64) {
        self.remove(key);
        let size = size_of_block(&content);
        if size > limit {
            return;
        }
        while self.bytes + size > limit {
            let Some((_, oldest)) = self.order.first_key_value() else {
                break;
            };
            self.remove(*oldest);
        }
        self.clock += 1;
        self.order.insert(self.clock, key);
        let last_use = self.clock;
        self.blocks.insert(key, Entry { content, last_use });
        self.bytes += size;
    }

    fn remove(&mut self, key: BlockKey) {
        if let Some(entry) = self.blocks.remove(&key) {
            self.order.remove(&entry.last_use);
            self.bytes -= size_of_block(&entry.content);
        }
    }
}

const fn size_of_block(content: &[u8]) -> u64 {
    content.len() as u64 + BLOCK_OVERHEAD
}
