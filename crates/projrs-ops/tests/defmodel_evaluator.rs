//! The evaluator of `defmodel` with grids in memory, after
//! `PROJ/test/unit/test_defmodel.cpp`.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use projrs_core::float_math::{cos, sin};
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};
use projrs_ops::transformation::defmodel::evaluator::{
    ComponentGrid, ComponentGrids, Evaluator, GridGeometry,
};
use projrs_ops::transformation::defmodel::file::{Component, MasterFile};
use serde_json::{Value, json};

/// One grid for every component.
struct Grids<G>(G);

impl<G: ComponentGrid> ComponentGrids for Grids<G> {
    fn with_grid<T>(
        &self,
        _index: usize,
        _component: &Component,
        _point: [f64; 2],
        action: impl Fn(&dyn ComponentGrid) -> Result<T, TransformError>,
    ) -> Result<Option<T>, TransformError> {
        action(&self.0).map(Some)
    }
}

const OUTSIDE: TransformError = TransformError::OutsideGrid;

/// A grid with offsets at four nodes from `first`.
#[derive(Clone, Copy)]
struct Nodes {
    geometry: GridGeometry,
    first: [usize; 2],
    /// Whether the nodes before `first` have the values of `first`.
    repeats_edge: bool,
    /// In the order 00, 10, 01, 11.
    horizontal: [[f64; 2]; 4],
    heights: [f64; 4],
}

impl Nodes {
    fn at(&self, x: usize, y: usize) -> Result<usize, TransformError> {
        let from = |index: usize, first: usize| {
            let offset = match index.checked_sub(first) {
                None if self.repeats_edge => Some(0),
                offset => offset,
            };
            offset.filter(|&offset| offset < 2)
        };
        let column = from(x, self.first[0]);
        let row = from(y, self.first[1]);
        Ok(column.ok_or(OUTSIDE)? + 2 * row.ok_or(OUTSIDE)?)
    }
}

impl ComponentGrid for Nodes {
    fn geometry(&self) -> GridGeometry {
        self.geometry
    }

    fn long_lat_offset(&self, x: usize, y: usize) -> Result<[f64; 2], TransformError> {
        let offset = self.horizontal[self.at(x, y)?];
        Ok(offset.map(|degrees| degrees * DEG_TO_RAD))
    }

    fn easting_northing_offset(&self, x: usize, y: usize) -> Result<[f64; 2], TransformError> {
        Ok(self.horizontal[self.at(x, y)?])
    }

    fn z_offset(&self, x: usize, y: usize) -> Result<f64, TransformError> {
        Ok(self.heights[self.at(x, y)?])
    }
}

fn bbox(extent: [f64; 4]) -> Value {
    json!({"type": "bbox", "parameters": {"bbox": extent}})
}

/// A model with one component.
fn model(
    members: Value,
    extent: [f64; 4],
    component_extent: [f64; 4],
    displacement: &str,
    interpolation: &str,
    time_function: Value,
) -> MasterFile {
    let mut file = json!({
        "file_type": "GeoTIFF",
        "format_version": "1.0",
        "source_crs": "EPSG:4959",
        "target_crs": "EPSG:7907",
        "definition_crs": "EPSG:4959",
        "extent": bbox(extent),
        "time_extent": {"first": "1900-01-01T00:00:00Z", "last": "2050-01-01T00:00:00Z"},
        "horizontal_offset_method": "addition",
        "vertical_offset_unit": "metre",
        "components": [{
            "displacement_type": displacement,
            "uncertainty_type": "none",
            "extent": bbox(component_extent),
            "spatial_model": {
                "type": "GeoTIFF",
                "interpolation_method": interpolation,
                "filename": "bla.tif"
            },
            "time_function": time_function
        }]
    });
    for (key, value) in members.as_object().unwrap() {
        file[key] = value.clone();
    }
    MasterFile::parse(file.to_string().as_bytes()).unwrap()
}

/// The time function of upstream's tests: one half from 2010 to 2020, zero outside.
fn half() -> Value {
    json!({"type": "piecewise", "parameters": {
        "before_first": "zero",
        "after_last": "zero",
        "model": [
            {"epoch": "2010-01-01T00:00:00Z", "scale_factor": 0.5},
            {"epoch": "2020-01-01T00:00:00Z", "scale_factor": 0.5}
        ]
    }})
}

const EXTENT: [f64; 4] = [158.0, -58.0, 194.0, -25.0];

/// The nodes (1, 3) to (2, 4) of a grid of 16 by 41 nodes from 160° E, 50° S.
fn degree_grid() -> Nodes {
    Nodes {
        geometry: GridGeometry {
            origin: [160.0 * DEG_TO_RAD, -50.0 * DEG_TO_RAD],
            step: [2.0 * DEG_TO_RAD, 0.5 * DEG_TO_RAD],
            size: [16, 41],
        },
        first: [1, 3],
        repeats_edge: false,
        horizontal: [[0.01, 0.03], [0.02, 0.03], [0.01, 0.04], [0.02, 0.04]],
        heights: [10.0, 11.0, 11.0, 12.0],
    }
}

#[test]
fn offsets_in_degrees() {
    let grids = Grids(degree_grid());
    let sphere = Ellipsoid::from_axes(1.0, 1.0).unwrap();
    for displacement in ["horizontal", "vertical", "3d"] {
        let members = json!({"horizontal_offset_unit": "degree"});
        let file = model(
            members,
            EXTENT,
            [160.0, -50.0, 190.0, -30.0],
            displacement,
            "bilinear",
            half(),
        );
        let evaluator = Evaluator::new(file, &sphere, true).unwrap();
        let forward = |x: f64, y: f64, time: f64| {
            let point = [x * DEG_TO_RAD, y * DEG_TO_RAD, 100.0];
            let out = evaluator.forward(&grids, point, time)?;
            Ok::<_, TransformError>([out[0] / DEG_TO_RAD, out[1] / DEG_TO_RAD, out[2]])
        };
        let horizontal = f64::from(u8::from(displacement != "vertical"));
        let vertical = f64::from(u8::from(displacement != "horizontal"));
        let check = |x: f64, y: f64, offsets: [f64; 3]| {
            let out = forward(x, y, 2018.0).unwrap();
            let expected = [
                x + 0.5 * horizontal * offsets[0],
                y + 0.5 * horizontal * offsets[1],
                100.0 + 0.5 * vertical * offsets[2],
            ];
            for (found, expected) in out.into_iter().zip(expected) {
                assert!((found - expected).abs() < 1e-9, "{displacement}: {out:?}");
            }
        };
        // A node, and a point a quarter and an eighth into the cell.
        check(162.0, -48.5, [0.01, 0.03, 10.0]);
        check(162.5, -48.4375, [0.012_5, 0.031_25, 10.375]);
        for (x, y) in [
            (158.0 - 0.1, -48.0),
            (194.0 + 0.1, -48.0),
            (162.0, -58.0 - 0.1),
            (162.0, -25.0 + 0.1),
        ] {
            assert_eq!(forward(x, y, 2018.0), Err(OUTSIDE));
        }
        for time in [1000.0, 3000.0] {
            assert_eq!(
                forward(162.0, -48.5, time),
                Err(TransformError::OutsideDomain)
            );
        }
        // Inside the model and outside the grid, and at a time with factor zero.
        for (x, y, time) in [
            (160.0 - 0.1, -48.5, 2018.0),
            (190.0 + 0.1, -48.5, 2018.0),
            (162.0, -50.0 - 0.1, 2018.0),
            (162.0, -30.0 + 0.1, 2018.0),
            (162.0, -48.5, 2000.0),
        ] {
            let out = forward(x, y, time).unwrap();
            assert!((out[0] - x).abs() < 1e-9 && (out[1] - y).abs() < 1e-9);
            assert_eq!(out[2], 100.0);
        }
    }
}

const GRID_MIN: [f64; 2] = [165.8, -37.5];
const GRID_MAX: [f64; 2] = [166.2, -37.2];
const METRE_OFFSETS: [[f32; 2]; 4] = [[0.4, -0.2], [0.5, -0.25], [0.8, -0.4], [1.0, -0.3]];
const METRE_HEIGHTS: [f32; 4] = [0.84, 0.75, 0.36, 0.0];

const A: f64 = 6_378_137.0;
const B: f64 = 6_356_752.314_140;

fn resolution() -> [f64; 2] {
    [GRID_MAX[0] - GRID_MIN[0], GRID_MAX[1] - GRID_MIN[1]]
}

/// A grid of 3 by 3 nodes, one cell before the region with offsets.
fn metre_evaluator(
    displacement: &str,
    interpolation: &str,
    method: &str,
) -> (Evaluator, Grids<Nodes>) {
    let [res_x, res_y] = resolution();
    let grid = Nodes {
        geometry: GridGeometry {
            origin: [
                (GRID_MIN[0] - res_x) * DEG_TO_RAD,
                (GRID_MIN[1] - res_y) * DEG_TO_RAD,
            ],
            step: [res_x * DEG_TO_RAD, res_y * DEG_TO_RAD],
            size: [3, 3],
        },
        first: [1, 1],
        repeats_edge: true,
        horizontal: METRE_OFFSETS.map(|offset| offset.map(f64::from)),
        heights: METRE_HEIGHTS.map(f64::from),
    };
    let members = json!({
        "horizontal_offset_unit": "metre",
        "horizontal_offset_method": method
    });
    let extent = [
        GRID_MIN[0] - res_x,
        GRID_MIN[1] - res_y,
        GRID_MAX[0],
        GRID_MAX[1],
    ];
    let file = model(members, EXTENT, extent, displacement, interpolation, half());
    let ellipsoid = Ellipsoid::from_axes(A, B).unwrap();
    (Evaluator::new(file, &ellipsoid, true).unwrap(), Grids(grid))
}

/// The change of a point in degrees, as metres to the east, north, and up.
fn moved(evaluator: &Evaluator, grids: &Grids<Nodes>, lon: f64, lat: f64) -> [f64; 3] {
    let point = [lon * DEG_TO_RAD, lat * DEG_TO_RAD, 100.0];
    let out = evaluator.forward(grids, point, 2018.0).unwrap();
    let (sinphi, cosphi) = (sin(point[1]), cos(point[1]));
    let x = A * A * cosphi * cosphi + B * B * sinphi * sinphi;
    [
        (out[0] - point[0]) * (A * A * cosphi) / x.sqrt(),
        (out[1] - point[1]) * A * A * B * B / (x.sqrt() * x),
        out[2] - point[2],
    ]
}

#[test]
fn offsets_in_metres() {
    let [res_x, res_y] = resolution();
    let [min_x, min_y] = GRID_MIN;
    let [max_x, max_y] = GRID_MAX;
    let corners = [
        (min_x, min_y, 0.4, -0.2),
        (max_x, min_y, 0.5, -0.25),
        (min_x, max_y, 0.8, -0.4),
        (max_x, max_y, 1.0, -0.3),
    ];
    let outside = [
        (min_x - res_x - 1e-11, min_y - res_y - 1e-11, 0.4, -0.2),
        (max_x + 1e-11, max_y + 1e-11, 1.0, -0.3),
    ];
    for (interpolation, middle) in [
        ("bilinear", (0.708_333_34, -0.320_833_34)),
        (
            "geocentric_bilinear",
            (0.708_369_204_460_884_4, -0.320_964_233_971_140_5),
        ),
    ] {
        let mut cases = corners.to_vec();
        cases.push((165.9, -37.3, middle.0, middle.1));
        if interpolation == "bilinear" {
            cases.extend(outside);
        }
        for (displacement, height) in [("horizontal", 0.0), ("3d", 0.4525)] {
            let (evaluator, grids) = metre_evaluator(displacement, interpolation, "addition");
            for &(lon, lat, de, dn) in &cases {
                let found = moved(&evaluator, &grids, lon, lat);
                assert!((found[0] - 0.5 * de).abs() < 1e-8, "{lon} {lat}: {found:?}");
                assert!((found[1] - 0.5 * dn).abs() < 1e-8, "{lon} {lat}: {found:?}");
                if (lon, lat) == (165.9, -37.3) {
                    assert!((found[2] - 0.5 * height).abs() < 1e-8, "{found:?}");
                }
            }
            // Other points in between must not change a result.
            let first = moved(&evaluator, &grids, min_x, min_y);
            moved(&evaluator, &grids, min_x - res_x / 2.0, min_y - res_y / 2.0);
            assert_eq!(moved(&evaluator, &grids, min_x, min_y), first);
        }
    }
}

#[test]
fn inverse_and_geocentric_method() {
    let (evaluator, grids) = metre_evaluator("3d", "bilinear", "addition");
    let start = [165.9 * DEG_TO_RAD, -37.3 * DEG_TO_RAD, 100.0];
    let there = evaluator.forward(&grids, start, 2018.0).unwrap();
    let back = evaluator.inverse(&grids, there, 2018.0).unwrap();
    assert!((back[0] - start[0]).abs() < 1e-10 * DEG_TO_RAD);
    assert!((back[1] - start[1]).abs() < 1e-10 * DEG_TO_RAD);
    assert!((back[2] - start[2]).abs() < 1e-4);

    let (evaluator, grids) = metre_evaluator("3d", "bilinear", "geocentric");
    let found = moved(&evaluator, &grids, GRID_MIN[0], GRID_MIN[1]);
    assert!((found[0] - 0.5 * 0.400_000_009_480_813_27).abs() < 1e-10);
    assert!((found[1] - 0.5 * -0.199_999_998_105_426_82).abs() < 1e-9);
    assert!((found[2] - 0.5 * 0.84).abs() < 1e-4);
}

#[test]
fn projected_crs() {
    let extent = [10000.0, 20000.0, 30000.0, 40000.0];
    let grid = Grids(Nodes {
        geometry: GridGeometry {
            origin: [10000.0, 20000.0],
            step: [20000.0, 20000.0],
            size: [2, 2],
        },
        first: [0, 0],
        repeats_edge: false,
        horizontal: [[0.4, -0.2], [0.5, -0.25], [0.8, -0.4], [1.0, -0.3]],
        heights: [0.0; 4],
    });
    let grs80 = Ellipsoid::from_axes(A, B).unwrap();
    let evaluator = |unit: &str, method: &str, interpolation: &str| {
        let members = json!({
            "horizontal_offset_unit": unit,
            "horizontal_offset_method": method
        });
        let constant = json!({"type": "constant"});
        let file = model(
            members,
            extent,
            extent,
            "horizontal",
            interpolation,
            constant,
        );
        Evaluator::new(file, &grs80, false)
    };
    let out = evaluator("metre", "addition", "bilinear")
        .unwrap()
        .forward(&grid, [10000.0, 20000.0, 100.0], 2018.0)
        .unwrap();
    assert!((out[0] - 10000.4).abs() < 1e-8);
    assert!((out[1] - 19999.8).abs() < 1e-8);
    assert_eq!(out[2], 100.0);
    assert!(evaluator("degree", "addition", "bilinear").is_err());
    assert!(evaluator("metre", "geocentric", "bilinear").is_err());
    assert!(evaluator("metre", "addition", "geocentric_bilinear").is_err());
}
