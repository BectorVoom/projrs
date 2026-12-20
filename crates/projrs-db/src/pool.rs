//! A pool of connections that several threads share.
//!
//! `docs/design/quint/connection_pool.qnt` is the model for this file.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// Opens connections on demand, up to a limit. Further users wait.
pub struct Pool<T, E> {
    open: Box<dyn Fn() -> Result<T, E> + Send + Sync>,
    limit: usize,
    state: Mutex<State<T>>,
    changed: Condvar,
}

struct State<T> {
    free: Vec<T>,
    /// Connections that exist or are being opened.
    opened: usize,
}

impl<T, E> Pool<T, E> {
    /// Creates a pool with at most `limit` connections, and at least one.
    pub fn new(limit: usize, open: impl Fn() -> Result<T, E> + Send + Sync + 'static) -> Self {
        Self {
            open: Box::new(open),
            limit: limit.max(1),
            state: Mutex::new(State {
                free: Vec::new(),
                opened: 0,
            }),
            changed: Condvar::new(),
        }
    }

    /// Runs `action` with a connection that no other user has.
    ///
    /// A connection goes back to the pool even if `action` panics. An action
    /// that uses the pool again needs a second connection, and waits forever if
    /// the limit does not allow one.
    ///
    /// # Errors
    /// Returns the error from opening a connection.
    pub fn with<R>(&self, action: impl FnOnce(&T) -> R) -> Result<R, E> {
        // Dropping the lease returns the connection, or gives up its place if
        // opening failed.
        let mut lease = Lease {
            pool: self,
            connection: self.take_free(),
        };
        let connection = match lease.connection.take() {
            Some(connection) => connection,
            // Opening can be slow, so it runs without the lock.
            None => (self.open)()?,
        };
        Ok(action(lease.connection.insert(connection)))
    }

    /// Waits for a free connection, or for a place to open one (`None`).
    fn take_free(&self) -> Option<T> {
        let mut state = self.lock();
        loop {
            if let Some(connection) = state.free.pop() {
                return Some(connection);
            }
            if state.opened < self.limit {
                state.opened += 1;
                return None;
            }
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// No code that can panic runs under this lock, so the state is valid even
    /// if the lock is poisoned.
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Lease<'a, T, E> {
    pool: &'a Pool<T, E>,
    connection: Option<T>,
}

impl<T, E> Drop for Lease<'_, T, E> {
    fn drop(&mut self) {
        let mut state = self.pool.lock();
        match self.connection.take() {
            Some(connection) => state.free.push(connection),
            None => state.opened -= 1,
        }
        drop(state);
        self.pool.changed.notify_one();
    }
}
