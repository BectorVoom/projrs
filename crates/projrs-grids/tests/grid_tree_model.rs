//! Grids inside other grids, compared with the table from
//! `docs/design/lean/Projrs/GridTree.lean`.

#![allow(clippy::unwrap_used)]

use projrs_grids::{
    Extent, Grid, GridError, GridSet, Hierarchy, Horizontal, HorizontalValues, Shift, Vertical,
    VerticalValues,
};

const TABLE: &str = include_str!("../../../tests/data/models/grid_tree.txt");

struct NoValues;

impl VerticalValues for NoValues {
    fn value_at(&self, _x: usize, _y: usize) -> Result<f32, GridError> {
        Ok(0.0)
    }

    fn is_missing(&self, _value: f32, _multiplier: f64) -> bool {
        false
    }

    fn has_changed(&self) -> bool {
        false
    }
}

impl HorizontalValues for NoValues {
    fn shift_at(&self, _x: usize, _y: usize, _is_east: bool) -> Result<Shift, GridError> {
        Ok(Shift {
            longitude: 0.0,
            latitude: 0.0,
        })
    }

    fn has_changed(&self) -> bool {
        false
    }
}

/// The extents of the file, and the grid that is expected at each half step.
type Row = (Vec<[f64; 2]>, Vec<Option<String>>);

fn table() -> Vec<Row> {
    let lines = TABLE.lines().filter(|line| !line.starts_with('#'));
    let rows: Vec<Row> = lines
        .map(|line| {
            let (file, found) = line.split_once(' ').unwrap();
            let extents = file.split(',').map(|extent| {
                let (low, high) = extent.split_once('-').unwrap();
                [low.parse().unwrap(), high.parse().unwrap()]
            });
            let found = found
                .split(',')
                .map(|id| (id != "-").then(|| id.to_owned()));
            (extents.collect(), found.collect())
        })
        .collect();
    assert_eq!(rows.len(), 303);
    rows
}

/// The model has one direction. The other one is the same or covers everything.
fn bounds([low, high]: [f64; 2], is_vertical: bool) -> [f64; 4] {
    if is_vertical {
        [0.0, low, 9.0, high]
    } else {
        [low, 0.0, high, 9.0]
    }
}

fn point(position: f64, is_vertical: bool) -> (f64, f64) {
    if is_vertical {
        (4.0, position)
    } else {
        (position, 4.0)
    }
}

#[test]
fn the_finest_grid_matches_the_model() {
    for is_vertical in [false, true] {
        for (extents, expected) in table() {
            let mut heights = Hierarchy::<Vertical>::default();
            let mut shifts = Hierarchy::<Horizontal>::default();
            for (id, ends) in extents.iter().enumerate() {
                let extent = Extent::new(false, bounds(*ends, is_vertical), [1.0, 1.0]);
                let values: Box<dyn VerticalValues> = Box::new(NoValues);
                let grid = Grid::new(id.to_string(), [2, 2], extent, values);
                heights.add("", "", grid);
                let values: Box<dyn HorizontalValues> = Box::new(NoValues);
                let grid = Grid::new(id.to_string(), [2, 2], extent, values);
                shifts.add("", "", grid);
            }
            let heights = GridSet::new(String::new(), "test", heights.finish());
            let shifts = GridSet::new(String::new(), "test", shifts.finish());
            for (half, expected) in expected.iter().enumerate() {
                let position = f64::from(u8::try_from(half).unwrap()) / 2.0;
                let (x, y) = point(position, is_vertical);
                let height = heights.grid_at(x, y).map(|grid| grid.name());
                let shift = shifts.grid_at(x, y).map(|grid| grid.name());
                assert_eq!(height, expected.as_deref(), "{extents:?} at {position}");
                assert_eq!(shift, expected.as_deref(), "{extents:?} at {position}");
            }
        }
    }
}
