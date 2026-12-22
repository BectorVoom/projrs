//! Pipelines, general parameters, and the errors of wrong definitions.

#![allow(clippy::unwrap_used)]

use std::f64::consts::FRAC_PI_2;

use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation, TransformError};
use projrs_ops::{OperationError, ProjOperation, Resources};

fn create(definition: &str) -> ProjOperation {
    ProjOperation::new(definition).unwrap()
}

fn error(definition: &str) -> OperationError {
    ProjOperation::new(definition).unwrap_err()
}

fn degrees(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD)
}

#[track_caller]
fn assert_near(actual: Coord, expected: Coord, tolerance: f64) {
    let near = |a: f64, b: f64| (a - b).abs() <= tolerance;
    let is_near = near(actual.x, expected.x)
        && near(actual.y, expected.y)
        && near(actual.z, expected.z)
        && near(actual.t, expected.t);
    assert!(is_near, "{actual:?} instead of {expected:?}");
}

#[test]
fn steps_run_in_order_and_back() {
    let pipeline = create(
        "+proj=pipeline +ellps=GRS80 +step +inv +proj=utm +zone=32 +step +proj=utm +zone=33",
    );
    let zone_32 = create("proj=utm zone=32")
        .forward(degrees(12.0, 55.0))
        .unwrap();
    let zone_33 = create("proj=utm zone=33")
        .forward(degrees(12.0, 55.0))
        .unwrap();
    assert_near(pipeline.forward(zone_32).unwrap(), zone_33, 1e-7);
    assert_near(pipeline.inverse(zone_33).unwrap(), zone_32, 1e-7);
    assert_eq!(pipeline.input_units(), IoUnits::Projected);
    assert_eq!(pipeline.output_units(), IoUnits::Projected);
}

#[test]
fn stacks_save_components() {
    let pipeline = create(
        "proj=pipeline step proj=push v_3 v_4 step proj=set v_3=1 v_4=2 \
         step proj=axisswap order=2,1 step proj=pop v_3 step proj=pop v_1 v_4",
    );
    let output = pipeline
        .forward(Coord::new(10.0, 20.0, 30.0, 40.0))
        .unwrap();
    // Nothing saved the first component, so `v_1` changes nothing.
    assert_eq!(output, Coord::new(20.0, 10.0, 30.0, 40.0));
    let back = pipeline.inverse(output).unwrap();
    assert_eq!(back, Coord::new(10.0, 20.0, 30.0, 40.0));
}

#[test]
fn stacks_start_empty_for_every_point() {
    let pipeline = create("proj=pipeline step proj=pop v_1 step proj=push v_1");
    for x in [1.0, 2.0] {
        let point = Coord::new(x, 0.0, 0.0, 0.0);
        assert_eq!(pipeline.forward(point).unwrap(), point);
    }
}

#[test]
fn steps_can_be_left_out_of_one_direction() {
    let pipeline = create(
        "proj=pipeline step proj=set v_1=1 omit_inv step proj=set v_2=2 omit_fwd step proj=noop",
    );
    let point = Coord::new(5.0, 6.0, 7.0, 8.0);
    assert_eq!(pipeline.forward(point).unwrap(), Coord { x: 1.0, ..point });
    assert_eq!(pipeline.inverse(point).unwrap(), Coord { y: 2.0, ..point });
}

#[test]
fn a_second_inversion_cancels_the_first() {
    let twice = create("proj=pipeline inv step proj=utm zone=32 inv");
    let expected = create("proj=utm zone=32").forward(degrees(12.0, 55.0));
    assert_eq!(twice.forward(degrees(12.0, 55.0)), expected);
}

#[test]
fn step_parameters_win_over_general_ones() {
    let pipeline = create("proj=pipeline zone=33 step proj=utm zone=32");
    let expected = create("proj=utm zone=32").forward(degrees(12.0, 55.0));
    assert_eq!(pipeline.forward(degrees(12.0, 55.0)), expected);
}

#[test]
fn units_of_steps_must_match() {
    let definition = "proj=pipeline step proj=merc step proj=merc";
    assert_eq!(
        error(definition),
        OperationError::MismatchedUnits { step: 1 }
    );
    // A step without units takes those of its neighbor.
    let definition = "proj=pipeline step proj=merc step proj=noop step proj=merc";
    assert!(matches!(
        error(definition),
        OperationError::MismatchedUnits { .. }
    ));
    let open = create("proj=pipeline step proj=noop step proj=merc");
    assert_eq!(open.input_units(), IoUnits::Radians);
}

#[test]
fn wrong_pipelines_are_rejected() {
    for definition in [
        "proj=pipeline",
        "step proj=pipeline step proj=merc",
        "proj=pipeline proj=merc step proj=merc",
        "proj=pipeline o_proj=merc step proj=merc",
        "proj=pipeline step proj=pipeline step proj=merc",
    ] {
        let error = error(definition);
        assert_eq!(error.upstream_code(), 1025, "{definition}: {error}");
    }
    assert_eq!(error("").upstream_code(), 1026);
    assert_eq!(error("ellps=GRS80").upstream_code(), 1026);
    assert_eq!(
        error("proj=pipeline step ellps=GRS80").upstream_code(),
        1026
    );
    assert_eq!(error("proj=unknown").upstream_code(), 1027);
}

/// Stands for an init file with a pipeline that contains itself.
struct Endless;

impl Resources for Endless {
    fn init_words(&self, name: &str) -> Result<Vec<String>, OperationError> {
        let words: &[&str] = match name {
            "file:loop" => &["proj=pipeline", "step", "init=file:loop"],
            "file:utm" => &["proj=utm", "zone=32", "ellps=GRS80"],
            "file:pipe" => &[
                "proj=pipeline",
                "step",
                "init=file:utm",
                "step",
                "proj=noop",
            ],
            _ => {
                return Err(OperationError::ResourceNotFound {
                    name: name.to_owned(),
                });
            }
        };
        Ok(words.iter().copied().map(str::to_owned).collect())
    }
}

#[test]
fn init_files_are_expanded() {
    let create = |definition| ProjOperation::with_resources(definition, &Endless);
    let point = degrees(12.0, 55.0);
    let expected = ProjOperation::new("proj=utm zone=32")
        .unwrap()
        .forward(point);
    assert_eq!(create("init=file:utm").unwrap().forward(point), expected);
    // A pipeline in a file can be a step of a pipeline.
    let nested = create("proj=pipeline step init=file:pipe step proj=noop").unwrap();
    assert_eq!(nested.forward(point), expected);
    let zone_33 = ProjOperation::new("proj=utm zone=33")
        .unwrap()
        .forward(point);
    assert_eq!(
        create("init=file:utm zone=33").unwrap().forward(point),
        zone_33
    );

    assert_eq!(create("init=file:none").unwrap_err().upstream_code(), 1029);
    assert_eq!(create("init=file:loop").unwrap_err().upstream_code(), 1025);
    let two = create("init=file:utm init=file:utm").unwrap_err();
    assert_eq!(two.upstream_code(), 1025);
}

#[test]
fn units_offsets_and_axes_change_the_output() {
    let plain = create("proj=merc ellps=WGS84")
        .forward(degrees(2.0, 1.0))
        .unwrap();
    let feet = create("proj=merc ellps=WGS84 x_0=100 y_0=-50 units=us-ft vunits=km axis=wsd")
        .forward(Coord {
            z: 5.0,
            ..degrees(2.0, 1.0)
        })
        .unwrap();
    let per_metre = 3937.0 / 1200.0;
    assert!(
        (feet.x + (plain.x + 100.0) * per_metre).abs() < 1e-6,
        "{feet:?}"
    );
    assert!(
        (feet.y + (plain.y - 50.0) * per_metre).abs() < 1e-6,
        "{feet:?}"
    );
    assert!((feet.z + 0.005).abs() < 1e-12, "{feet:?}");
}

#[test]
fn longitudes_can_leave_the_usual_range() {
    let point = degrees(170.0, 10.0);
    let x = |definition: &str| create(definition).forward(point).unwrap().x;
    assert!(x("proj=merc lon_0=-20") < 0.0);
    assert!(x("proj=merc lon_0=-20 over") > 2.0e7);
    let wrapped = create("proj=longlat lon_wrap=180").forward(degrees(-10.0, 0.0));
    assert!((wrapped.unwrap().x - 350.0 * DEG_TO_RAD).abs() < 1e-12);
    let paris = create("proj=longlat pm=paris")
        .forward(degrees(2.0, 0.0))
        .unwrap();
    assert!((paris.x / DEG_TO_RAD - (2.0 - 2.337_229_166_666_667)).abs() < 1e-12);
}

#[test]
fn a_zero_shift_changes_only_the_ellipsoid() {
    let point = Coord {
        z: 100.0,
        ..degrees(12.0, 55.0)
    };
    let shift = create("proj=longlat ellps=bessel towgs84=0,0,0");
    let cart = create("proj=pipeline step proj=cart ellps=WGS84 step inv proj=cart ellps=bessel");
    assert_near(
        shift.forward(point).unwrap(),
        cart.forward(point).unwrap(),
        1e-9,
    );
    assert_near(
        shift.inverse(shift.forward(point).unwrap()).unwrap(),
        point,
        1e-7,
    );
    let same = create("proj=longlat datum=WGS84").forward(point).unwrap();
    assert_eq!(same, point);
}

#[test]
fn geocentric_coordinates_have_two_names() {
    let point = Coord {
        z: 100.0,
        ..degrees(12.0, 55.0)
    };
    let geocentric = create("proj=geocent ellps=GRS80");
    let expected = create("proj=cart ellps=GRS80").forward(point).unwrap();
    assert_eq!(geocentric.forward(point).unwrap(), expected);
    assert_near(geocentric.inverse(expected).unwrap(), point, 1e-8);
    assert_eq!(geocentric.output_units(), IoUnits::Cartesian);
}

#[test]
fn a_missing_grid_is_an_error_unless_it_is_optional() {
    assert_eq!(
        error("proj=longlat nadgrids=none.gsb").upstream_code(),
        1029
    );
    let optional = create("proj=longlat datum=NAD27");
    assert_eq!(optional.forward(degrees(1.0, 2.0)), Ok(degrees(1.0, 2.0)));
    create("proj=longlat nadgrids=none.gsb disable_grid_presence_check");
}

#[test]
fn wrong_general_parameters_are_rejected() {
    for definition in [
        "proj=merc ellps=none",
        "proj=merc a=-1",
        "proj=merc a=1 es=1",
        "proj=merc a=1 rf=0",
        "proj=merc a=1 R_lat_a=91",
        "proj=merc lat_0=91",
        "proj=merc k_0=0",
        "proj=merc units=none",
        "proj=merc to_meter=1/0",
        "proj=merc to_meter=0",
        "proj=merc pm=none",
        "proj=merc axis=en",
        "proj=merc axis=eeu",
        "proj=merc lon_wrap=36000",
        "proj=merc datum=none",
        "proj=utm zone=61",
        "proj=utm zone=1x",
        "proj=utm R=1",
        "proj=tmerc algo=none",
        "proj=axisswap order=1,1",
        "proj=axisswap order=3,1",
        "proj=axisswap order=5",
        "proj=axisswap order=1",
    ] {
        let error = error(definition);
        assert_eq!(error.upstream_code(), 1027, "{definition}: {error}");
    }
    assert_eq!(error("proj=merc no_defs").upstream_code(), 1026);
    assert_eq!(error("proj=axisswap").upstream_code(), 1028);
    assert_eq!(
        error("proj=axisswap order=2,1 axis=neu").upstream_code(),
        1028
    );
}

#[test]
fn bad_points_are_rejected() {
    let merc = create("proj=merc");
    let too_far = Coord::from_xy(0.0, FRAC_PI_2 + 1e-9);
    assert_eq!(
        merc.forward(too_far),
        Err(TransformError::InvalidCoordinate)
    );
    assert_eq!(
        merc.inverse(Coord::ERROR),
        Err(TransformError::OutsideDomain)
    );
    let nan = Coord {
        t: f64::NAN,
        ..Coord::default()
    };
    assert!(merc.forward(nan).unwrap().x.is_nan());
}

#[test]
fn free_spelling_is_accepted() {
    let tidy = create("+proj=utm +zone=32 +ellps=GRS80");
    let free = create("  proj  =  utm;  zone  =32  ellps= GRS80");
    let point = degrees(12.0, 55.0);
    assert_eq!(tidy.forward(point), free.forward(point));
}
