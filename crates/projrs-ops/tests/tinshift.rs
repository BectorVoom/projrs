//! `tinshift` with the JSON files from upstream's test data.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod grid_files;

use std::sync::Arc;

use grid_files::TestFiles;
use projrs_core::{Coord, Operation, TransformError};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, MemoryFile};
use projrs_ops::{OperationError, ProjOperation, Resources};
use serde_json::{Value, json};

fn create(definition: &str) -> Result<ProjOperation, OperationError> {
    ProjOperation::with_resources(definition, &TestFiles::default())
}

fn op(definition: &str) -> ProjOperation {
    create(definition).unwrap()
}

fn run(
    operation: &ProjOperation,
    is_forward: bool,
    x: f64,
    y: f64,
    z: f64,
) -> Result<Coord, TransformError> {
    let coord = Coord::new(x, y, z, 0.0);
    if is_forward {
        operation.forward(coord)
    } else {
        operation.inverse(coord)
    }
}

#[test]
fn missing_file_parameter_fails() {
    let error = create("proj=tinshift").unwrap_err();
    assert!(matches!(
        error,
        OperationError::MissingParameter { parameter: "file" }
    ));
}

#[test]
fn missing_file_fails() {
    let error = create("proj=tinshift +file=i_do_not_exist").unwrap_err();
    assert!(matches!(error, OperationError::Grid(_)));
    assert_eq!(error.upstream_code(), 1029);
}

#[test]
fn geopackage_files_need_a_reader() {
    let error = create("proj=tinshift +file=tests/tinshift_crs_implicit.gpkg").unwrap_err();
    assert!(matches!(error, OperationError::InvalidModel { .. }));
}

#[test]
fn invalid_json_file_fails() {
    let error = create("proj=tinshift +file=proj.ini").unwrap_err();
    assert!(matches!(error, OperationError::InvalidModel { .. }));
}

// Expected values below are taken from PROJ/test/gie/tinshift.gie and
// PROJ/test/unit/test_tinshift.cpp.

#[test]
fn gie_crs_implicit_forward_and_inverse() {
    let operation = op("proj=tinshift +file=tests/tinshift_crs_implicit.json");
    let out = run(&operation, true, 2.0, 49.0, 0.0).unwrap();
    assert!((out.x - 2.1).abs() < 1e-10);
    assert!((out.y - 49.1).abs() < 1e-10);

    let roundtrip = run(&operation, false, out.x, out.y, out.z).unwrap();
    assert!((roundtrip.x - 2.0).abs() < 1e-10);
    assert!((roundtrip.y - 49.0).abs() < 1e-10);
}

#[test]
fn gie_crs_implicit_outside_returns_domain_error() {
    let operation = op("proj=tinshift +file=tests/tinshift_crs_implicit.json");
    let result = run(&operation, true, 0.0, 0.0, 0.0);
    assert_eq!(result.unwrap_err(), TransformError::OutsideDomain);
    let result = run(&operation, false, 0.0, 0.0, 0.0);
    assert_eq!(result.unwrap_err(), TransformError::OutsideDomain);
}

#[test]
fn gie_kkj_etrs_file() {
    let operation = op("proj=tinshift +file=tests/tinshift_simplified_kkj_etrs.json");
    let out = run(&operation, true, 3_210_000.0, 6_700_000.0, 0.0).unwrap();
    assert!((out.x - 209_948.321_7).abs() < 0.0001);
    assert!((out.y - 6_697_187.000_9).abs() < 0.0001);
    let back = run(&operation, false, out.x, out.y, out.z).unwrap();
    assert!((back.x - 3_210_000.0).abs() < 0.0001);
    assert!((back.y - 6_700_000.0).abs() < 0.0001);
}

#[test]
fn gie_n60_n2000_vertical_file() {
    let operation = op("proj=tinshift +file=tests/tinshift_simplified_n60_n2000.json");
    let out = run(&operation, true, 3_210_000.0, 6_700_000.0, 10.0).unwrap();
    assert!((out.x - 3_210_000.0).abs() < 0.0001);
    assert!((out.y - 6_700_000.0).abs() < 0.0001);
    assert!((out.z - 10.2886).abs() < 0.0001);
    let back = run(&operation, false, out.x, out.y, out.z).unwrap();
    assert!((back.x - 3_210_000.0).abs() < 0.0001);
    assert!((back.y - 6_700_000.0).abs() < 0.0001);
    assert!((back.z - 10.0).abs() < 0.0001);
}

#[test]
fn gie_fallback_nearest_side() {
    let operation = op("proj=tinshift +file=tests/tinshift_fallback_nearest_side.json");
    let out = run(&operation, true, 2.0, 3.0, 0.0).unwrap();
    assert!((out.x - 4.0).abs() < 1e-10);
    assert!((out.y - 6.0).abs() < 1e-10);
    let back = run(&operation, false, out.x, out.y, out.z).unwrap();
    assert!((back.x - 2.0).abs() < 1e-10);
    assert!((back.y - 3.0).abs() < 1e-10);
}

#[test]
fn gie_fallback_nearest_centroid() {
    let operation = op("proj=tinshift +file=tests/tinshift_fallback_nearest_centroid.json");
    let out = run(&operation, true, 3.0, 0.0, 0.0).unwrap();
    assert!((out.x - 3.0).abs() < 1e-10);
    assert!((out.y - 0.0).abs() < 1e-10);
    let back = run(&operation, false, out.x, out.y, out.z).unwrap();
    assert!((back.x - 3.0).abs() < 1e-10);
    assert!((back.y - 0.0).abs() < 1e-10);
}

/// A single file with the name `model.json`.
#[derive(Clone, Default)]
struct OneFile(String, Arc<BlockCache>);

impl GridFiles for OneFile {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let content = self.0.clone().into_bytes();
        Ok(Arc::new(MemoryFile::new(name.to_owned(), content)))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.1
    }
}

impl Resources for OneFile {
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(self.clone())
    }
}

/// Creates the operation for a file with this content.
fn create_model(content: &Value) -> Result<ProjOperation, OperationError> {
    let files = OneFile(content.to_string(), Arc::default());
    ProjOperation::with_resources("proj=tinshift file=model.json", &files)
}

/// The content of a file that moves points, with vertices of source and target.
fn horizontal(vertices: &Value) -> Value {
    json!({
        "file_type": "triangulation_file",
        "format_version": "1.0",
        "input_crs": "EPSG:2393",
        "output_crs": "EPSG:3067",
        "transformed_components": ["horizontal"],
        "vertices_columns": ["source_x", "source_y", "target_x", "target_y"],
        "triangles_columns": ["idx_vertex1", "idx_vertex2", "idx_vertex3"],
        "vertices": vertices,
        "triangles": [[0, 1, 2]],
    })
}

/// The triangle of upstream's tests.
fn triangle() -> Value {
    horizontal(&json!([
        [0, 0, 101, 101],
        [0, 1, 100, 101],
        [1, 1, 100, 100]
    ]))
}

/// Checks pairs of source and target in both directions.
fn check(content: &Value, pairs: &[[[f64; 3]; 2]]) {
    let operation = create_model(content).unwrap();
    for [source, target] in pairs {
        let out = run(&operation, true, source[0], source[1], source[2]).unwrap();
        assert_eq!([out.x, out.y, out.z], *target);
        let back = run(&operation, false, target[0], target[1], target[2]).unwrap();
        assert_eq!([back.x, back.y, back.z], *source);
    }
}

// Upstream: test_tinshift.cpp tinshift.basic
#[test]
fn a_triangle_moves_points() {
    let pairs = [
        [[0.0, 0.0, 1000.0], [101.0, 101.0, 1000.0]],
        [[0.0, 1.0, 1000.0], [100.0, 101.0, 1000.0]],
        [[1.0, 1.0, 1000.0], [100.0, 100.0, 1000.0]],
        [[0.0, 0.5, 1000.0], [100.5, 101.0, 1000.0]],
        [[0.5, 0.5, 1000.0], [100.5, 100.5, 1000.0]],
        [[0.5, 0.75, 1000.0], [100.25, 100.5, 1000.0]],
    ];
    check(&triangle(), &pairs);
    let outside = run(&create_model(&triangle()).unwrap(), true, -0.1, 0.0, 1000.0);
    assert_eq!(outside.unwrap_err(), TransformError::OutsideDomain);
}

// Upstream: test_tinshift.cpp tinshift.basic
#[test]
fn a_triangle_changes_heights() {
    let mut content = triangle();
    let pairs = [
        [[0.0, 0.0, 1000.0], [0.0, 0.0, 1000.1]],
        [[0.5, 0.75, 1000.0], [0.5, 0.75, 1000.325]],
    ];
    content["transformed_components"] = json!(["vertical"]);
    content["vertices_columns"] = json!(["source_x", "source_y", "source_z", "target_z"]);
    content["vertices"] = json!([[0, 0, 10.5, 10.6], [0, 1, 15.0, 15.2], [1, 1, 17.5, 18.0]]);
    check(&content, &pairs);

    content["vertices_columns"] = json!(["source_x", "source_y", "offset_z"]);
    content["vertices"] = json!([[0, 0, 0.1], [0, 1, 0.2], [1, 1, 0.5]]);
    check(&content, &pairs);

    content["transformed_components"] = json!(["horizontal", "vertical"]);
    let columns = json!(["source_x", "source_y", "target_x", "target_y", "offset_z"]);
    content["vertices_columns"] = columns;
    content["vertices"] = json!([
        [0, 0, 101, 101, 0.1],
        [0, 1, 100, 101, 0.2],
        [1, 1, 100, 100, 0.5]
    ]);
    let pairs = [
        [[0.0, 0.0, 1000.0], [101.0, 101.0, 1000.1]],
        [[0.5, 0.75, 1000.0], [100.25, 100.5, 1000.325]],
    ];
    check(&content, &pairs);
}

// Upstream: test_tinshift.cpp tinshift.basic
#[test]
fn without_usable_triangles_there_is_no_nearest_one() {
    let mut content = triangle();
    content["format_version"] = json!("1.1");
    content["fallback_strategy"] = json!("nearest_side");
    let mut empty = content.clone();
    empty["triangles"] = json!([]);
    let mut short_side = content.clone();
    short_side["vertices"] = json!([[0, 0, 101, 101], [0, 1, 100, 101], [0, 1, 100, 100]]);
    let mut line = content;
    line["vertices"] = json!([[0, 0, 101, 101], [0, 0.5, 100, 101], [0, 1, 100, 100]]);
    for content in [empty, short_side, line] {
        let result = run(&create_model(&content).unwrap(), true, 1.0, 1.0, 1.0);
        assert_eq!(result.unwrap_err(), TransformError::OutsideDomain);
    }
}

// Upstream: test_tinshift.cpp tinshift.basic
#[test]
fn wrong_files_are_refused() {
    let with = |changes: Value| {
        let mut content = triangle();
        for (key, value) in changes.as_object().unwrap() {
            content[key] = value.clone();
        }
        content
    };
    let mut without_type = triangle();
    without_type.as_object_mut().unwrap().remove("file_type");
    for content in [
        json!(null),
        json!({}),
        without_type,
        with(json!({"fallback_strategy": "none"})),
        with(json!({"format_version": "1.1", "fallback_strategy": "invalid"})),
        with(json!({"name": 1})),
        with(json!({"links": [{"href": 1}]})),
        with(json!({"authority": "me"})),
        with(json!({"transformed_components": ["sideways"]})),
        with(json!({"transformed_components": ["vertical"]})),
        with(json!({"vertices_columns": ["source_x", "source_y"]})),
        with(json!({"triangles_columns": ["idx_vertex1", "idx_vertex2"]})),
        with(json!({"vertices": [[0, 0, 1]]})),
        with(json!({"vertices": [[0, 0, 1, "1"]]})),
        with(json!({"triangles": [[0, 1, 3]]})),
        with(json!({"triangles": [[0, 1, -1]]})),
        with(json!({"triangles": [[0, 1]]})),
    ] {
        let error = create_model(&content).unwrap_err();
        assert!(
            matches!(error, OperationError::InvalidModel { .. }),
            "{content}"
        );
    }
}

#[test]
fn small_triangles_are_found() {
    // The sides have about one metre, if the coordinates are degrees.
    let operation = create_model(&horizontal(&json!([
        [0, 0, 1, 1],
        [0, 1e-5, 1, 2],
        [1e-6, 1e-5, 2, 2]
    ])))
    .unwrap();
    let out = run(&operation, true, 0.0, 0.5e-5, 0.0).unwrap();
    assert!((out.x - 1.0).abs() < 1e-9 && (out.y - 1.5).abs() < 1e-9);
}

#[test]
fn a_triangle_without_an_area_is_not_used() {
    let operation = create_model(&horizontal(&json!([
        [0, 0, 1, 1],
        [1, 1, 2, 2],
        [2, 2, 3, 3]
    ])))
    .unwrap();
    let result = run(&operation, true, 1.0, 1.0, 0.0);
    assert_eq!(result.unwrap_err(), TransformError::OutsideDomain);
}

#[test]
fn wrong_models_name_the_problem() {
    let files = OneFile("{\"file_type\": 1}".to_owned(), Arc::default());
    let error = ProjOperation::with_resources("proj=tinshift file=a.json", &files).unwrap_err();
    assert_eq!(error.upstream_code(), 1029);
    let text = error.to_string();
    assert!(
        text.contains("a.json") && text.contains("file_type"),
        "{text}"
    );
}
