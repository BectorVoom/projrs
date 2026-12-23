//! All kinds of blocks of GeoTIFF files. libtiff wrote the files, with
//! `xtask/reference-driver/tiff_writer.c`, which also says what they contain.

#![cfg(feature = "geotiff")]
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use projrs_grids::{
    BlockCache, Generic, GenericValues, GridError, GridFile, GridFiles, GridKind, GridSet,
    MemoryFile,
};

/// One file with this content under any name.
struct Content(Vec<u8>, Arc<BlockCache>);

impl GridFiles for Content {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        Ok(Arc::new(MemoryFile::new(name.to_owned(), self.0.clone())))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.1
    }
}

fn open(content: Vec<u8>) -> Result<GridSet<Generic>, GridError> {
    Generic::open(&Content(content, Arc::default()), "blocks.tif")
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/reference/tiff")
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(folder().join(format!("{name}.tif"))).unwrap()
}

/// Calls `check` with every node and its values.
fn each_node(values: &dyn GenericValues, mut check: impl FnMut(usize, usize, usize, f32)) {
    for y in 0..30 {
        for x in 0..40 {
            for sample in 0..values.sample_count() {
                check(x, y, sample, values.value_at(x, y, sample).unwrap());
            }
        }
    }
}

#[test]
fn every_kind_of_block_gives_the_values() {
    let mut count = 0;
    for entry in std::fs::read_dir(folder()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        if name == "scaled" {
            continue;
        }
        let grids = open(std::fs::read(&path).unwrap()).unwrap();
        let grid = &grids.grids()[0];
        assert_eq!([grid.width(), grid.height()], [40, 30], "{name}");
        let values = grid.values().unwrap();
        let samples = if name.ends_with("-many") { 20 } else { 3 };
        assert_eq!(values.sample_count(), samples, "{name}");
        let fraction = if name.starts_with('f') { 0.25 } else { 0.0 };
        each_node(values, |x, y, sample, value| {
            // The file has the northern row first.
            let expected = (1000 * sample + 40 * (29 - y) + x) as f32 + fraction;
            assert_eq!(value, expected, "{name}: {x} {y} {sample}");
        });
        count += 1;
    }
    assert_eq!(count, 32);
}

#[test]
fn no_data_has_no_scale() {
    let grids = open(read("scaled")).unwrap();
    let values = grids.grids()[0].values().unwrap();
    each_node(values, |x, y, _, value| {
        let stored = (40 * (29 - y) + x) as f32;
        let expected = if stored == 5.0 {
            stored
        } else {
            stored * 0.5 + 100.0
        };
        assert_eq!(value, expected, "{x} {y}");
    });
}

/// Returns the position of the value of a tag in the first directory of a small
/// little-endian file.
fn position(content: &[u8], code: u16) -> usize {
    let number = |at: usize| usize::from(u16::from_le_bytes([content[at], content[at + 1]]));
    let start = number(4) + (number(6) << 16);
    let tags = (0..number(start)).map(|index| start + 2 + 12 * index);
    tags.clone()
        .find(|at| number(*at) == usize::from(code))
        .unwrap()
        + 8
}

#[test]
fn a_block_that_was_left_out_is_an_error() {
    const TILE_BYTE_COUNTS: u16 = 325;
    let mut content = read("f32-lzw-3-tc-l");
    let at = position(&content, TILE_BYTE_COUNTS);
    let list = u32::from_le_bytes(content[at..at + 4].try_into().unwrap()) as usize;
    // libtiff writes small numbers in two bytes.
    assert_eq!(content[at - 6..at - 4], [3, 0]);
    content[list..list + 2].fill(0);
    let grids = open(content).unwrap();
    let values = grids.grids()[0].values().unwrap();
    // The first tile is in the north west.
    assert!(values.value_at(0, 29, 0).is_err());
    assert!(values.value_at(0, 14, 0).is_err());
    assert!(values.value_at(16, 29, 0).is_ok());
    assert!(values.value_at(0, 13, 0).is_ok());
}

#[test]
fn damaged_blocks_are_errors_or_other_values() {
    for name in ["f32-lzw-3-tc-l", "f32-deflate-2-sc-l", "i32-lzw-1-sc-l"] {
        let content = read(name);
        for step in 0..60 {
            let mut damaged = content.clone();
            let at = 8 + step * (content.len() - 8) / 60;
            for byte in damaged.iter_mut().skip(at).take(4) {
                *byte ^= 0xa5;
            }
            // Only the lack of a panic or an endless loop matters here.
            let Ok(grids) = open(damaged) else { continue };
            for grid in grids.grids() {
                let values = grid.values().unwrap();
                for [x, y] in [[0, 0], [20, 15], [39, 29]] {
                    let _ = values.value_at(x, y, 0);
                }
            }
        }
    }
}

#[test]
fn rectangles_have_the_values_of_their_nodes() {
    for name in ["f32-lzw-3-tc-l", "f32-deflate-2-sp-b"] {
        let grids = open(read(name)).unwrap();
        let values = grids.grids()[0].values().unwrap();
        let mut found = Vec::new();
        assert!(
            values
                .values_at([14, 12], [4, 6], &[2, 0], &mut found)
                .unwrap()
        );
        let mut expected = Vec::new();
        for y in 12..18 {
            for x in 14..18 {
                for sample in [2, 0] {
                    expected.push(values.value_at(x, y, sample).unwrap());
                }
            }
        }
        assert_eq!(found, expected);
        for (start, count) in [
            ([37, 0], [4, 1]),
            ([0, 29], [1, 2]),
            ([usize::MAX, 0], [2, 1]),
        ] {
            assert!(values.values_at(start, count, &[0], &mut found).is_err());
        }
    }
}
