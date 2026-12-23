//! `defmodel`: the master file and the time functions, after
//! `PROJ/test/unit/test_defmodel.cpp`, and the cases of `PROJ/test/gie/defmodel.gie`.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod grid_files;

use std::sync::Arc;

use grid_files::TestFiles;
use projrs_core::float_math::{cos, exp};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::{Coord, DEG_TO_RAD, Operation, RAD_TO_DEG, TransformError};
use projrs_grids::GridFiles;
use projrs_ops::transformation::defmodel::file::{
    Component, Displacement, HorizontalMethod, HorizontalUnit, Interpolation, MasterFile,
};
use projrs_ops::transformation::defmodel::time::{
    Epoch, Extrapolation, TimeFunction, decimal_year,
};
use projrs_ops::{OperationError, ProjOperation, Resources};
use serde_json::{Value, json};

fn minimal() -> Value {
    json!({
        "file_type": "GeoTIFF",
        "format_version": "1.0",
        "source_crs": "EPSG:4959",
        "target_crs": "EPSG:7907",
        "definition_crs": "EPSG:4959",
        "extent": {"type": "bbox", "parameters": {"bbox": [158, -58, 194, -25]}},
        "time_extent": {"first": "1900-01-01T00:00:00Z", "last": "2050-01-01T00:00:00Z"},
        "components": []
    })
}

/// A file with every member, and one component for each time function.
fn full() -> Value {
    let component = |kind: &str, parameters: Value| {
        json!({
            "description": "description",
            "displacement_type": "horizontal",
            "uncertainty_type": "none",
            "horizontal_uncertainty": 0.01,
            "vertical_uncertainty": 0.02,
            "extent": {"type": "bbox", "parameters": {"bbox": [158, -58, 194, -25]}},
            "spatial_model": {
                "type": "GeoTIFF",
                "interpolation_method": "bilinear",
                "filename": "nzgd2000-ndm-grid02.tif",
                "md5_checksum": "49fce8ab267be2c8d00d43683060a032"
            },
            "time_function": {"type": kind, "parameters": parameters}
        })
    };
    let epoch = |year: u32| format!("{year}-01-01T00:00:00Z");
    let mut file = minimal();
    let members = json!({
        "name": "name",
        "version": "version",
        "publication_date": "2018-07-01T00:00:00Z",
        "license": "license",
        "description": "description",
        "authority": {
            "name": "authority_name",
            "url": "authority_url",
            "address": "authority_address",
            "email": "authority_email"
        },
        "links": [{"href": "href", "rel": "rel", "type": "type", "title": "title"}],
        "reference_epoch": "2000-01-01T00:00:00Z",
        "uncertainty_reference_epoch": "2018-12-15T00:00:00Z",
        "horizontal_offset_method": "addition",
        "horizontal_offset_unit": "metre",
        "vertical_offset_unit": "metre",
        "horizontal_uncertainty_type": "circular 95% confidence limit",
        "horizontal_uncertainty_unit": "metre",
        "vertical_uncertainty_type": "95% confidence limit",
        "vertical_uncertainty_unit": "metre",
        "components": [
            component("constant", json!({})),
            component("velocity", json!({"reference_epoch": epoch(2000)})),
            component("step", json!({"step_epoch": epoch(2000)})),
            component("reverse_step", json!({"step_epoch": epoch(2000)})),
            component("piecewise", json!({
                "before_first": "zero",
                "after_last": "constant",
                "model": [
                    {"epoch": epoch(2016), "scale_factor": 0.5},
                    {"epoch": epoch(2017), "scale_factor": 1.0},
                    {"epoch": epoch(2017), "scale_factor": 2.0},
                    {"epoch": epoch(2018), "scale_factor": 1.0}
                ]
            })),
            component("exponential", json!({
                "reference_epoch": epoch(2000),
                "end_epoch": epoch(2001),
                "relaxation_constant": 2.0,
                "before_scale_factor": 0.0,
                "initial_scale_factor": 1.0,
                "final_scale_factor": 3.0
            })),
        ]
    });
    for (key, value) in members.as_object().unwrap() {
        file[key] = value.clone();
    }
    file
}

fn parse(value: &Value) -> Result<MasterFile, String> {
    MasterFile::parse(value.to_string().as_bytes())
}

#[test]
fn basic() {
    for text in ["foo", "null", "{}"] {
        assert!(MasterFile::parse(text.as_bytes()).is_err(), "{text}");
    }
    let file = parse(&minimal()).unwrap();
    assert_eq!(file.file_type, "GeoTIFF");
    assert_eq!(file.format_version, "1.0");
    assert_eq!(file.source_crs, "EPSG:4959");
    assert_eq!(file.target_crs, "EPSG:7907");
    assert_eq!(file.definition_crs, "EPSG:4959");
    assert_eq!(file.extent, [158.0, -58.0, 194.0, -25.0]);
    assert_eq!(file.time_extent[0].text, "1900-01-01T00:00:00Z");
    assert_eq!(file.time_extent[1].text, "2050-01-01T00:00:00Z");
    assert!(file.components.is_empty());

    for key in minimal().as_object().unwrap().keys() {
        let mut value = minimal();
        value.as_object_mut().unwrap().remove(key);
        assert!(parse(&value).is_err(), "without {key}");
    }
    let wrong = [
        ("/definition_crs", json!("EPSG:4326")),
        ("/file_type", json!(1)),
        ("/extent", json!({"parameters": {}})),
        ("/extent", json!({"type": "bbox"})),
        ("/extent/parameters", json!({})),
        ("/extent/parameters/bbox", json!("foo")),
        ("/extent/parameters/bbox", json!([0, 1, 2])),
        ("/extent/parameters/bbox", json!([0, 1, 2, "foo"])),
        ("/time_extent", json!("foo")),
        ("/time_extent", json!({"last": "2050-01-01T00:00:00Z"})),
        ("/time_extent", json!({"first": "1900-01-01T00:00:00Z"})),
    ];
    for (place, replacement) in wrong {
        let mut value = minimal();
        *value.pointer_mut(place).unwrap() = replacement;
        assert!(parse(&value).is_err(), "{value}");
    }
}

#[test]
fn every_member() {
    let file = parse(&full()).unwrap();
    assert_eq!(file.name, "name");
    assert_eq!(file.version, "version");
    assert_eq!(file.publication_date, "2018-07-01T00:00:00Z");
    assert_eq!(file.license, "license");
    assert_eq!(file.description, "description");
    assert_eq!(file.authority.name, "authority_name");
    assert_eq!(file.authority.url, "authority_url");
    assert_eq!(file.authority.address, "authority_address");
    assert_eq!(file.authority.email, "authority_email");
    assert_eq!(file.links.len(), 1);
    let link = &file.links[0];
    assert_eq!(
        [&link.href, &link.rel, &link.kind, &link.title],
        ["href", "rel", "type", "title"]
    );
    assert_eq!(file.reference_epoch, "2000-01-01T00:00:00Z");
    assert_eq!(file.uncertainty_reference_epoch, "2018-12-15T00:00:00Z");
    assert_eq!(
        file.horizontal_offset_method,
        Some(HorizontalMethod::Addition)
    );
    assert_eq!(file.horizontal_offset_unit, Some(HorizontalUnit::Metre));
    assert_eq!(file.vertical_offset_unit, "metre");
    assert_eq!(
        file.horizontal_uncertainty_type,
        "circular 95% confidence limit"
    );
    assert_eq!(file.horizontal_uncertainty_unit, "metre");
    assert_eq!(file.vertical_uncertainty_type, "95% confidence limit");
    assert_eq!(file.vertical_uncertainty_unit, "metre");

    assert_eq!(file.components.len(), 6);
    let component: &Component = &file.components[0];
    assert_eq!(component.description, "description");
    assert_eq!(component.displacement, Displacement::Horizontal);
    assert_eq!(component.uncertainty_type, "none");
    assert_eq!(component.horizontal_uncertainty, Some(0.01));
    assert_eq!(component.vertical_uncertainty, Some(0.02));
    assert_eq!(component.extent, [158.0, -58.0, 194.0, -25.0]);
    assert_eq!(component.model_type, "GeoTIFF");
    assert_eq!(component.interpolation, Interpolation::Bilinear);
    assert_eq!(component.filename, "nzgd2000-ndm-grid02.tif");
    assert_eq!(component.md5_checksum, "49fce8ab267be2c8d00d43683060a032");
    assert_eq!(component.time_function, TimeFunction::Constant);

    let epoch = |year: u32| Epoch::new(&format!("{year}-01-01T00:00:00Z")).unwrap();
    let functions: Vec<_> = file.components.iter().map(|c| &c.time_function).collect();
    assert_eq!(
        *functions[1],
        TimeFunction::Velocity {
            reference: epoch(2000)
        }
    );
    assert_eq!(*functions[2], TimeFunction::Step { step: epoch(2000) });
    assert_eq!(
        *functions[3],
        TimeFunction::ReverseStep { step: epoch(2000) }
    );
    assert_eq!(
        *functions[4],
        TimeFunction::Piecewise {
            before_first: Extrapolation::Zero,
            after_last: Extrapolation::Constant,
            model: vec![
                (epoch(2016), 0.5),
                (epoch(2017), 1.0),
                (epoch(2017), 2.0),
                (epoch(2018), 1.0)
            ],
        }
    );
    assert_eq!(
        *functions[5],
        TimeFunction::Exponential {
            reference: epoch(2000),
            end: epoch(2001),
            relaxation_constant: 2.0,
            before_scale_factor: 0.0,
            initial_scale_factor: 1.0,
            final_scale_factor: 3.0,
        }
    );
}

#[test]
fn error_cases() {
    let wrong = [
        ("/horizontal_offset_method", "unsupported"),
        ("/horizontal_offset_unit", "unsupported"),
        ("/vertical_offset_unit", "unsupported"),
        (
            "/components/0/spatial_model/interpolation_method",
            "unsupported",
        ),
        ("/components/0/displacement_type", "unsupported"),
        ("/components/4/time_function/parameters/model", "foo"),
        (
            "/components/4/time_function/parameters/before_first",
            "illegal",
        ),
        (
            "/components/4/time_function/parameters/after_last",
            "illegal",
        ),
        ("/components/0/time_function/type", "unsupported"),
    ];
    for (place, text) in wrong {
        let mut value = full();
        *value.pointer_mut(place).unwrap() = json!(text);
        assert!(parse(&value).is_err(), "{place}");
    }
    let mut value = full();
    value["horizontal_offset_method"] = json!("geocentric");
    assert!(parse(&value).is_ok());
    let mut value = full();
    value["horizontal_offset_unit"] = json!("degree");
    assert!(parse(&value).is_ok());
    value["horizontal_offset_method"] = json!("geocentric");
    assert!(parse(&value).is_err());
    let mut value = full();
    value["components"][1]["spatial_model"]["interpolation_method"] = json!("geocentric_bilinear");
    assert!(parse(&value).is_ok());
    value["horizontal_offset_unit"] = json!("degree");
    assert!(parse(&value).is_err());
    let mut value = full();
    value["components"][5]["time_function"]["parameters"]["relaxation_constant"] = json!(0);
    assert!(parse(&value).is_err());
}

#[test]
fn iso_8601() {
    let day = 86400.0;
    let cases = [
        ("2000-01-01T00:00:00Z", 2000.0),
        (
            "2000-02-29T12:00:00Z",
            2000.0 + (59.0 * day + 12.0 * 3600.0) / (366.0 * day),
        ),
        (
            "2000-12-31T23:59:59Z",
            2000.0 + (366.0 * day - 1.0) / (366.0 * day),
        ),
        ("2001-01-01T00:00:00Z", 2001.0),
        (
            "2001-02-28T12:00:00Z",
            2001.0 + (58.0 * day + 12.0 * 3600.0) / (365.0 * day),
        ),
        (
            "2001-12-31T23:59:59Z",
            2001.0 + (365.0 * day - 1.0) / (365.0 * day),
        ),
    ];
    for (text, year) in cases {
        assert_eq!(decimal_year(text), Ok(year), "{text}");
    }
    for text in [
        "",
        "0000-01-01T00:00:00Z",
        "2001-02-29T00:00:00Z",
        "2000-13-01T00:00:00Z",
        "2000-01-32T00:00:00Z",
        "2000-01-01T24:00:00Z",
        "2000-01-01T00:60:00Z",
        "2000-01-01T00:00:61Z",
    ] {
        assert!(decimal_year(text).is_err(), "{text}");
    }
}

/// The function of a component of [`full`].
fn function(index: usize) -> TimeFunction {
    parse(&full()).unwrap().components[index]
        .time_function
        .clone()
}

fn check_values(function: &TimeFunction, cases: &[(f64, f64)]) {
    for &(time, value) in cases {
        let found = function.value_at(time);
        assert!((found - value).abs() < 1e-6, "{time}: {found}, not {value}");
    }
}

#[test]
fn simple_time_functions() {
    check_values(&function(0), &[(1999.0, 1.0), (2000.0, 1.0), (2001.0, 1.0)]);
    check_values(
        &function(1),
        &[(1999.0, -1.0), (2000.0, 0.0), (2001.0, 1.0)],
    );
    check_values(
        &function(2),
        &[(1999.99, 0.0), (2000.0, 1.0), (2001.0, 1.0)],
    );
    check_values(
        &function(3),
        &[(1999.99, -1.0), (2000.0, 0.0), (2001.0, 0.0)],
    );
    let exponential = |time: f64| 1.0 + 2.0 * (1.0 - exp(-(time - 2000.0) / 2.0));
    check_values(
        &function(5),
        &[
            (1999.99, 0.0),
            (2000.0, 1.0),
            (2000.5, exponential(2000.5)),
            (2001.0, exponential(2001.0)),
            (2002.0, exponential(2001.0)),
        ],
    );
}

#[test]
fn piecewise_time_function() {
    check_values(
        &function(4),
        &[
            (2015.99, 0.0),
            (2016.0, 0.5),
            (2016.5, 0.75),
            (2017.0 - 1e-9, 1.0),
            (2017.0, 2.0),
            (2017.5, 1.5),
            (2018.0, 1.0),
            (2019.0, 1.0),
        ],
    );
    let points = |points: &[(u32, f64)]| -> Vec<(Epoch, f64)> {
        let points = points.iter().map(|&(year, factor)| {
            let epoch = Epoch::new(&format!("{year}-01-01T00:00:00Z")).unwrap();
            (epoch, factor)
        });
        points.collect()
    };
    let with = |before_first, after_last, model: &[(u32, f64)]| TimeFunction::Piecewise {
        before_first,
        after_last,
        model: points(model),
    };
    use Extrapolation::{Constant, Linear, Zero};
    let all = [(2016, 0.5), (2017, 1.0), (2017, 2.0), (2018, 1.0)];
    check_values(&with(Constant, Zero, &all), &[(2015.5, 0.5), (2018.5, 0.0)]);
    check_values(
        &with(Linear, Constant, &all),
        &[(2015.5, 0.25), (2018.5, 1.0)],
    );
    check_values(&with(Zero, Linear, &all), &[(2018.5, 0.5)]);
    check_values(&with(Zero, Zero, &[]), &[(2015.0, 0.0)]);
    let single = [(2016, 0.5)];
    check_values(
        &with(Linear, Linear, &single),
        &[(2015.5, 0.5), (2016.5, 0.5)],
    );
    let twice = [(2016, 0.5), (2016, 1.0)];
    check_values(
        &with(Linear, Linear, &twice),
        &[(2015.5, 0.5), (2016.5, 1.0)],
    );
}

/// The test files with an answer for the one projected CRS of the models.
#[derive(Debug, Default)]
struct Database(TestFiles);

impl Resources for Database {
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        self.0.grid_files()
    }

    fn read_definition(&self, text: &str) -> Option<UserObject> {
        let text = match text {
            "EPSG:2193" => "+proj=tmerc +lon_0=173 +ellps=GRS80 +type=crs",
            other => other,
        };
        UserInputReader::new().read(text).ok()
    }
}

fn create(definition: &str) -> Result<ProjOperation, OperationError> {
    ProjOperation::with_resources(definition, &Database::default())
}

#[test]
fn errors_of_the_definition() {
    let code = |definition: &str| create(definition).unwrap_err().upstream_code();
    assert_eq!(code("proj=defmodel"), 1026);
    assert_eq!(code("proj=defmodel model=i_do_not_exist"), 1029);
    assert_eq!(code("proj=defmodel model=proj.ini"), 1029);
}

#[test]
fn a_point_needs_a_time() {
    let operation =
        create("proj=defmodel model=tests/simple_model_degree_horizontal.json").unwrap();
    let point = Coord::new(2.0 * DEG_TO_RAD, 49.0 * DEG_TO_RAD, 30.0, f64::INFINITY);
    assert_eq!(operation.forward(point), Err(TransformError::MissingTime));
    assert_eq!(operation.inverse(point), Err(TransformError::MissingTime));
}

/// Checks a case of a model in geographic coordinates, in degrees, both ways.
fn check_degrees(operation: &ProjOperation, from: [f64; 4], to: [f64; 3], tolerance: f64) {
    let [x, y, z, t] = from;
    let start = Coord::new(x * DEG_TO_RAD, y * DEG_TO_RAD, z, t);
    let there = operation.forward(start).unwrap();
    let found = [there.x * RAD_TO_DEG, there.y * RAD_TO_DEG, there.z];
    // A tolerance in metres on the ground.
    let degrees = tolerance / 111_000.0;
    assert!(
        (found[0] - to[0]).abs() * cos(to[1] * DEG_TO_RAD) < degrees,
        "{found:?}"
    );
    assert!((found[1] - to[1]).abs() < degrees, "{found:?}");
    assert!((found[2] - to[2]).abs() < tolerance, "{found:?}");
}

fn check_roundtrip(operation: &ProjOperation, from: [f64; 4]) {
    let [x, y, z, t] = from;
    let start = Coord::new(x * DEG_TO_RAD, y * DEG_TO_RAD, z, t);
    let back = operation
        .inverse(operation.forward(start).unwrap())
        .unwrap();
    assert!((back.x - start.x).abs() < 1e-11, "{back:?}");
    assert!((back.y - start.y).abs() < 1e-11, "{back:?}");
    assert!((back.z - start.z).abs() < 1e-3, "{back:?}");
}

fn model(name: &str) -> ProjOperation {
    create(&format!(
        "proj=defmodel model=tests/simple_model_{name}.json"
    ))
    .unwrap()
}

#[test]
fn degrees() {
    let point = [2.0, 49.0, 30.0, 2020.0];
    check_degrees(&model("degree_horizontal"), point, [3.0, 51.0, 30.0], 5e-4);
    let both = model("degree_3d");
    check_degrees(&both, point, [3.0, 51.0, 33.0], 1e-4);
    check_roundtrip(&both, point);
}

#[test]
fn metres_in_mercator() {
    for (name, height) in [
        ("metre_horizontal", 30.0),
        ("metre_3d", 33.0),
        ("metre_3d_geocentric", 33.0),
    ] {
        let definition = format!(
            "proj=pipeline step inv proj=merc step proj=defmodel \
             model=tests/simple_model_{name}.json step proj=merc"
        );
        let operation = create(&definition).unwrap();
        let start = Coord::new(10.0, 20.0, 30.0, 2020.0);
        let there = operation.forward(start).unwrap();
        assert!((there.x - 11.0).abs() < 5e-4, "{name}: {there:?}");
        assert!((there.y - 22.0).abs() < 5e-4, "{name}: {there:?}");
        assert!((there.z - height).abs() < 5e-4, "{name}: {there:?}");
        let back = operation.inverse(there).unwrap();
        assert!((back.x - start.x).abs() < 5e-4, "{name}: {back:?}");
        assert!((back.y - start.y).abs() < 5e-4, "{name}: {back:?}");
    }
}

#[test]
fn projected_model() {
    let operation = model("projected");
    for (x, y, to) in [
        (
            1_500_200.0,
            5_400_400.0,
            [1_500_200.588, 5_400_399.722, 30.6084],
        ),
        (1_500_000.0, 5_400_000.0, [1_500_000.4, 5_399_999.8, 30.84]),
        (1_501_000.0, 5_400_000.0, [1_501_000.5, 5_399_999.75, 30.75]),
        (1_500_000.0, 5_401_000.0, [1_500_000.8, 5_400_999.6, 30.36]),
        (1_501_000.0, 5_401_000.0, [1_501_001.0, 5_400_999.7, 30.0]),
    ] {
        let start = Coord::new(x, y, 30.0, 2020.0);
        let there = operation.forward(start).unwrap();
        assert!((there.x - to[0]).abs() < 5e-4, "{there:?}");
        assert!((there.y - to[1]).abs() < 5e-4, "{there:?}");
        assert!((there.z - to[2]).abs() < 5e-4, "{there:?}");
        let back = operation.inverse(there).unwrap();
        assert!(
            (back.x - x).abs() < 5e-4 && (back.y - y).abs() < 5e-4,
            "{back:?}"
        );
    }
}

#[test]
fn vertical_and_wrap() {
    let vertical = model("metre_vertical");
    for x in [2.0, 362.0] {
        let point = [x, 49.0, 30.0, 2020.0];
        check_degrees(&vertical, point, [2.0, 49.0, 33.0], 5e-4);
    }
    for name in ["wrap_east", "wrap_west"] {
        let point = [165.9, -37.3, 10.0, 2020.0];
        check_degrees(&model(name), point, [165.9, -37.3, 10.4525], 5e-4);
    }
}

#[test]
fn near_a_pole() {
    let operation = model("polar");
    for (x, y, to) in [
        (20.0, -90.0, [27.474_324_536_5, -89.999_974_772_1, 18.0]),
        (120.0, -90.0, [27.473_793_409_8, -89.999_974_771_8, 18.0]),
        (
            235.0,
            -89.5,
            [-124.998_663_857_1, -89.500_022_370_8, 17.375],
        ),
        (45.0, -89.5, [44.999_129_539_2, -89.499_975_943_8, 18.546_9]),
    ] {
        check_degrees(&operation, [x, y, 15.0, 2020.0], to, 1e-4);
    }
}
