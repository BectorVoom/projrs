//! Values between nodes, compared with the table from
//! `docs/design/lean/Projrs/Bilinear.lean`.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::sync::Arc;

use projrs_core::DEG_TO_RAD;
use projrs_grids::{
    BlockCache, GridError, GridFile, GridFiles, GridList, Horizontal, MemoryFile, Vertical,
};

const TABLE: &str = include_str!("../../../tests/data/models/bilinear.txt");
/// The node values of the model, from the south-west and row by row.
const NODES: [f32; 9] = [3.0, -7.0, 12.0, 5.0, 0.0, -4.0, -9.0, 8.0, 1.0];

struct OneFile(Vec<u8>, Arc<BlockCache>);

impl GridFiles for OneFile {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        Ok(Arc::new(MemoryFile::new(name.to_owned(), self.0.clone())))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.1
    }
}

/// Column, row, and value of each line. A step has four parts.
fn table() -> Vec<[i32; 3]> {
    let lines = TABLE.lines().filter(|line| !line.starts_with('#'));
    let rows: Vec<[i32; 3]> = lines
        .map(|line| {
            let numbers = line.split(' ').map(|number| number.parse().unwrap());
            numbers.collect::<Vec<_>>().try_into().unwrap()
        })
        .collect();
    assert_eq!(rows.len(), 81);
    rows
}

#[test]
fn heights_match_the_model() {
    let mut file = Vec::new();
    // South and west in degrees, then the steps.
    for number in [10.0, 20.0, 1.0, 1.0_f64] {
        file.extend(number.to_be_bytes());
    }
    file.extend([0, 0, 0, 3, 0, 0, 0, 3]);
    file.extend(NODES.iter().flat_map(|value| value.to_be_bytes()));
    let files = Arc::new(OneFile(file, Arc::default()));
    let grids = GridList::<Vertical>::open(files, "test.gtx").unwrap();
    for [x, y, expected] in table() {
        let degrees = [20.0 + f64::from(x) / 4.0, 10.0 + f64::from(y) / 4.0];
        // Radians cannot hold the corners exactly, so stay just inside.
        let place = degrees.map(|value| value * DEG_TO_RAD);
        let place = [
            place[0].clamp(20.0 * DEG_TO_RAD, 22.0 * DEG_TO_RAD),
            place[1].clamp(10.0 * DEG_TO_RAD, 12.0 * DEG_TO_RAD),
        ];
        let value = grids.value_at(place, 1.0).unwrap();
        let expected = f64::from(expected) / 16.0;
        assert!(
            (value - expected).abs() < 1e-11,
            "{x} {y}: {value} instead of {expected}"
        );
    }
}

#[test]
fn shifts_match_the_model() {
    /// Makes the shifts smaller than a step.
    const SCALE: f32 = 1.0 / 1024.0;

    let mut file = b"CTABLE V2".to_vec();
    file.resize(96, 0);
    // West, south, and the steps in radians. Binary fractions are exact.
    for number in [0.5, 0.25, 0.125, 0.125_f64] {
        file.extend(number.to_le_bytes());
    }
    file.extend([3, 0, 0, 0, 3, 0, 0, 0]);
    file.resize(160, 0);
    for value in NODES {
        // Western longitudes are positive in the file.
        file.extend((-value * SCALE).to_le_bytes());
        file.extend((2.0 * value * SCALE).to_le_bytes());
    }
    let files = Arc::new(OneFile(file, Arc::default()));
    let grids = GridList::<Horizontal>::open(files, "test.ct2").unwrap();
    for [x, y, expected] in table() {
        let place = [0.5 + f64::from(x) / 32.0, 0.25 + f64::from(y) / 32.0];
        let shift = f64::from(expected) / 16.0 * f64::from(SCALE);
        let shifted = grids.apply(place, true).unwrap();
        assert_eq!(
            shifted,
            [place[0] + shift, place[1] + 2.0 * shift],
            "{x} {y}"
        );
    }
}
