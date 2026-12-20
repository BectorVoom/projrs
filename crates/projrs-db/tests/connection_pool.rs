//! Tests for the connection pool.
//!
//! The steps follow `docs/design/quint/connection_pool.qnt`.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, mpsc};
use std::time::Duration;

use projrs_db::testing::Pool;

fn counting_pool(limit: usize) -> (Pool<usize, &'static str>, Arc<AtomicUsize>) {
    let opened = Arc::new(AtomicUsize::new(0));
    let counter = opened.clone();
    let pool = Pool::new(limit, move || Ok(counter.fetch_add(1, Ordering::SeqCst)));
    (pool, opened)
}

// Model run: thirdUserWaitsTest
#[test]
fn third_user_waits_for_a_free_connection() {
    let (pool, opened) = counting_pool(2);
    let pool = Arc::new(pool);
    let (sender, receiver) = mpsc::channel();
    let thread = pool
        .with(|&first| {
            let thread = pool
                .with(|&second| {
                    assert_eq!((first, second), (0, 1));
                    let waiting = pool.clone();
                    let thread = std::thread::spawn(move || {
                        let connection = waiting.with(|&connection| connection).unwrap();
                        sender.send(connection).unwrap();
                    });
                    // Nothing can arrive while both connections are in use.
                    assert!(receiver.recv_timeout(Duration::from_millis(50)).is_err());
                    thread
                })
                .unwrap();
            // The second connection is free again, and the first is still in use.
            assert_eq!(receiver.recv_timeout(Duration::from_secs(10)), Ok(1));
            thread
        })
        .unwrap();
    thread.join().unwrap();
    assert_eq!(opened.load(Ordering::SeqCst), 2);
}

// Model step: openFails
#[test]
fn failed_opening_is_not_counted() {
    let fails = Arc::new(AtomicBool::new(true));
    let switch = fails.clone();
    let pool = Pool::new(1, move || {
        if switch.load(Ordering::SeqCst) {
            Err("no")
        } else {
            Ok(7)
        }
    });
    assert_eq!(pool.with(|_| ()).err(), Some("no"));
    assert_eq!(pool.with(|_| ()).err(), Some("no"));
    fails.store(false, Ordering::SeqCst);
    assert_eq!(pool.with(|&connection| connection), Ok(7));
}

// A waiting user must wake up when another user's opening fails.
#[test]
fn waiting_users_wake_up_after_a_failed_opening() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (entered, started) = mpsc::channel();
    let gate = Arc::new(Barrier::new(2));
    let (counter, inner_gate) = (calls.clone(), gate.clone());
    let pool = Arc::new(Pool::new(1, move || {
        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
            entered.send(()).unwrap();
            inner_gate.wait();
            Err("no")
        } else {
            Ok(1)
        }
    }));
    let opening = pool.clone();
    let first = std::thread::spawn(move || opening.with(|_| ()).is_err());
    started.recv().unwrap();
    let waiting = pool.clone();
    let (sender, receiver) = mpsc::channel();
    let second = std::thread::spawn(move || sender.send(waiting.with(|_| ()).is_ok()).unwrap());
    assert!(receiver.recv_timeout(Duration::from_millis(50)).is_err());
    gate.wait();
    assert!(first.join().unwrap());
    assert_eq!(receiver.recv_timeout(Duration::from_secs(10)), Ok(true));
    second.join().unwrap();
}

// Properties: oneUserEach, noneLost, limitHolds
#[test]
fn many_threads_never_share_a_connection() {
    let (pool, opened) = counting_pool(3);
    let in_use: Vec<AtomicBool> = (0..3).map(|_| AtomicBool::new(false)).collect();
    std::thread::scope(|scope| {
        for _ in 0..12 {
            scope.spawn(|| {
                for _ in 0..500 {
                    pool.with(|&connection| {
                        assert!(!in_use[connection].swap(true, Ordering::SeqCst));
                        std::thread::yield_now();
                        in_use[connection].store(false, Ordering::SeqCst);
                    })
                    .unwrap();
                }
            });
        }
    });
    assert!(opened.load(Ordering::SeqCst) <= 3);
}

#[test]
fn a_panic_returns_the_connection() {
    let (pool, opened) = counting_pool(1);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pool.with(|_| panic!("expected by the test"))
    }));
    assert!(result.is_err());
    assert_eq!(pool.with(|&connection| connection), Ok(0));
    assert_eq!(opened.load(Ordering::SeqCst), 1);
}
