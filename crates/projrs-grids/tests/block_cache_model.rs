//! The block cache, compared with the model in `docs/design/quint/block_cache.qnt`.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use projrs_grids::{BlockCache, BlockKey};
use serde::Deserialize;

const RUNS: &str = include_str!("../../../tests/data/models/block_cache.json");
/// Bytes in one part of the model.
const PART: u64 = 128;

#[derive(Deserialize)]
struct Model {
    rules: BTreeSet<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    limit: u64,
    events: Vec<Event>,
    /// Key and load of the blocks at the end.
    kept: Vec<(u64, u64)>,
    rules: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Event {
    name: String,
    key: u64,
    load: u64,
    parts: u64,
    bytes: u64,
}

const fn key(block: u64) -> BlockKey {
    BlockKey {
        file: 1,
        grid: 2,
        block,
    }
}

/// A block with the number of its load. One part of it is the bookkeeping.
fn content(event: &Event) -> Vec<u8> {
    vec![u8::try_from(event.load).unwrap(); usize::try_from((event.parts - 1) * PART).unwrap()]
}

fn check_block(block: &[u8], event: &Event, place: &str) {
    assert_eq!(block, content(event), "{place}");
}

/// Replays events until the innermost load ends, and returns its event.
fn replay<'a>(
    cache: &BlockCache,
    events: &mut std::slice::Iter<'a, Event>,
    place: &str,
) -> Option<&'a Event> {
    while let Some(event) = events.next() {
        match event.name.as_str() {
            "hit" => {
                let block = cache.get_or_load(key(event.key), || Err("not in the cache"));
                check_block(&block.unwrap(), event, place);
            }
            "miss" => {
                // Other events happen while the load runs.
                let mut end = None;
                let result = cache.get_or_load(key(event.key), || {
                    let last = replay(cache, events, place).unwrap();
                    assert_eq!(last.key, event.key, "{place}");
                    end = Some(last);
                    if last.name == "loaded" {
                        Ok(content(last))
                    } else {
                        Err("failed")
                    }
                });
                let end = end.unwrap();
                assert_eq!(result.is_ok(), end.name == "loaded", "{place}");
                if let Ok(block) = result {
                    check_block(&block, end, place);
                }
                assert_eq!(cache.bytes(), end.bytes * PART, "{place}");
            }
            "clear" => cache.clear(),
            "loaded" | "failed" => return Some(event),
            other => panic!("unknown event {other}"),
        }
        if event.name != "miss" {
            assert_eq!(cache.bytes(), event.bytes * PART, "{place}");
        }
    }
    None
}

#[test]
fn the_cache_matches_the_model() {
    let model: Model = serde_json::from_str(RUNS).unwrap();
    let mut covered = BTreeSet::new();
    for (number, case) in model.cases.iter().enumerate() {
        let place = format!("case {number}");
        let cache = BlockCache::new(case.limit * PART);
        assert!(replay(&cache, &mut case.events.iter(), &place).is_none());
        for block in 1..=4 {
            let expected = case.kept.iter().find(|(key, _)| *key == block);
            let found = cache.get_or_load(key(block), || Err(())).ok();
            assert_eq!(
                found.map(|content| u64::from(content[0])),
                expected.map(|(_, load)| *load),
                "{place}, block {block}"
            );
        }
        covered.extend(case.rules.iter().cloned());
    }
    assert_eq!(covered, model.rules, "every rule of the model has a case");
}

#[test]
fn files_have_different_blocks() {
    let cache = BlockCache::new(10_000);
    let (first, second) = (cache.next_file(), cache.next_file());
    assert_ne!(first, second);
    for file in [first, second] {
        for grid in 0..2 {
            let id = BlockKey {
                file,
                grid,
                block: 0,
            };
            let value = vec![u8::try_from(file * 2 + u64::from(grid)).unwrap()];
            let block = cache.get_or_load(id, || Ok::<_, ()>(value.clone()));
            assert_eq!(*block.unwrap(), *value);
        }
    }
}
