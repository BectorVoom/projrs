//! Whole operations against the Rust code for the CPU.
//!
//! Add a line to [`CASES`] for every new kernel, with parameters that take each branch.

use projrs_compute::{Device, Threads};
use projrs_core::device_program::Program;
use projrs_core::float_math::{cos, hypot};
use projrs_core::{Coord, IoUnits, Operation, TransformError};
use projrs_kernels::status;
use projrs_ops::ProjOperation;

use crate::{devices, fractions};

/// `gpu-strict` in `docs/DESIGN.md` section 7.4.
const LINEAR_LIMIT: f64 = 1e-5;
const ANGULAR_LIMIT: f64 = 1e-10;

/// Random points per case.
const POINTS: usize = 20_000;

/// The definition, and the area around its center: half the width and height, in
/// degrees or metres.
const CASES: &[(&str, [f64; 2])] = &[
    ("+proj=merc +ellps=GRS80", [180.0, 89.9]),
    (
        "+proj=merc +lat_ts=40 +lon_0=170 +x_0=1000 +y_0=-500 +ellps=bessel",
        [180.0, 89.0],
    ),
    ("+proj=merc +R=6371000 +units=us-ft", [180.0, 89.9]),
    ("+proj=merc +a=6378137 +rf=5", [180.0, 89.0]),
    ("+proj=webmerc +ellps=WGS84", [180.0, 89.9]),
    (
        "+proj=merc +ellps=GRS80 +over +pm=paris +axis=neu",
        [180.0, 85.0],
    ),
    (
        "+proj=merc +ellps=GRS80 +geoc +vunits=ft +z_0=10",
        [180.0, 85.0],
    ),
    ("+proj=utm +zone=31 +ellps=GRS80", [180.0, 90.0]),
    ("+proj=utm +zone=60 +south +ellps=intl", [180.0, 90.0]),
    ("+proj=utm +zone=32 +ellps=bessel +approx", [20.0, 80.0]),
    (
        "+proj=tmerc +lat_0=49 +lon_0=-2 +k=0.9996 +x_0=400000 +y_0=-100000 +ellps=airy",
        [10.0, 80.0],
    ),
    (
        "+proj=tmerc +lat_0=-40 +lon_0=175 +a=6378137 +rf=5",
        [45.0, 90.0],
    ),
    (
        "+proj=tmerc +lat_0=-40 +lon_0=175 +a=6378137 +rf=5 +approx",
        [20.0, 80.0],
    ),
    ("+proj=tmerc +algo=auto +lon_0=9 +ellps=GRS80", [12.0, 85.0]),
    (
        "+proj=tmerc +lat_0=30 +lon_0=100 +k=0.9 +R=6371000",
        [180.0, 90.0],
    ),
    ("+proj=etmerc +lon_0=0 +ellps=WGS84", [85.0, 90.0]),
    ("+proj=cart +ellps=GRS80", [180.0, 90.0]),
    ("+proj=cart +R=6371000", [180.0, 90.0]),
    ("+proj=geocent +ellps=bessel +units=km", [180.0, 90.0]),
    (
        "+proj=longlat +ellps=GRS80 +pm=ferro +lon_wrap=180",
        [180.0, 90.0],
    ),
    ("+proj=axisswap +order=2,-1", [1e6, 1e6]),
    ("+proj=axisswap +order=-3,1,-2", [1e6, 1e6]),
    ("+proj=axisswap +order=4,-3,2,1", [1e6, 1e6]),
    (
        "+proj=unitconvert +xy_in=us-ft +xy_out=m +z_in=ft +z_out=m",
        [1e6, 1e6],
    ),
    (
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad \
         +step +proj=merc +ellps=GRS80",
        [180.0, 85.0],
    ),
    (
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +v_1 \
         +step +proj=cart +ellps=GRS80 +step +proj=push +v_3 +step +inv +proj=cart +ellps=bessel \
         +step +proj=pop +v_3 +step +proj=pop +v_1 +v_3 +v_4 +step +proj=merc +ellps=bessel",
        [180.0, 85.0],
    ),
    ("+proj=stere +lat_0=90 +ellps=GRS80", [180.0, 90.0]),
    ("+proj=stere +lat_0=-90 +ellps=GRS80", [180.0, 90.0]),
    ("+proj=stere +lat_0=45 +ellps=GRS80", [175.0, 89.9]),
    ("+proj=stere +lat_0=0 +ellps=GRS80", [175.0, 89.9]),
    ("+proj=stere +lat_0=90 +R=6371000", [180.0, 90.0]),
    ("+proj=stere +lat_0=-90 +R=6371000", [180.0, 90.0]),
    ("+proj=stere +lat_0=45 +R=6371000", [175.0, 89.9]),
    ("+proj=stere +lat_0=0 +R=6371000", [175.0, 89.9]),
    ("+proj=stere +lat_0=90 +a=6378137 +rf=5", [180.0, 90.0]),
    ("+proj=stere +lat_0=-90 +a=6378137 +rf=5", [180.0, 90.0]),
    ("+proj=stere +lat_0=45 +a=6378137 +rf=5", [175.0, 89.9]),
    ("+proj=stere +lat_0=0 +a=6378137 +rf=5", [175.0, 89.9]),
    (
        "+proj=stere +lat_0=90 +lat_ts=70 +lon_0=-45 +x_0=1000 +y_0=-500 +ellps=WGS84",
        [180.0, 90.0],
    ),
    (
        "+proj=stere +lat_0=-90 +lat_ts=-71 +lon_0=170 +ellps=WGS84",
        [180.0, 90.0],
    ),
    (
        "+proj=stere +lat_0=90 +lat_ts=70 +k=0.9 +R=6371000",
        [180.0, 90.0],
    ),
    (
        "+proj=stere +lat_0=-33 +lon_0=179 +k=0.97 +x_0=5 +y_0=7 +ellps=bessel",
        [180.0, 30.0],
    ),
    (
        "+proj=stere +lat_0=-60 +lon_0=-170 +R=6371000 +units=us-ft",
        [180.0, 55.0],
    ),
    (
        "+proj=lcc +lat_1=49 +lat_2=44 +lat_0=46.5 +lon_0=3 +x_0=700000 +y_0=6600000 +ellps=GRS80",
        [180.0, 90.0],
    ),
    (
        "+proj=lcc +lat_1=-20 +lat_2=-40 +lat_0=-30 +lon_0=170 +ellps=intl",
        [180.0, 90.0],
    ),
    (
        "+proj=lcc +lat_1=30 +k_0=0.99 +lon_0=-100 +ellps=clrk66",
        [180.0, 90.0],
    ),
    (
        "+proj=lcc +lat_1=30 +lat_2=60 +a=6378137 +rf=5",
        [180.0, 90.0],
    ),
    ("+proj=lcc +lat_1=30 +lat_2=60 +R=6371000", [180.0, 90.0]),
    ("+proj=lcc +lat_1=-30 +lat_2=-60 +R=6371000", [180.0, 90.0]),
    (
        "+proj=aea +lat_1=29.5 +lat_2=45.5 +lat_0=23 +lon_0=-96 +ellps=GRS80",
        [180.0, 90.0],
    ),
    (
        "+proj=aea +lat_1=-18 +lat_2=-36 +lon_0=132 +ellps=WGS84",
        [180.0, 90.0],
    ),
    (
        "+proj=aea +lat_1=30 +lat_2=60 +a=6378137 +rf=5",
        [180.0, 89.0],
    ),
    ("+proj=aea +lat_1=30 +lat_2=60 +R=6371000", [180.0, 89.9]),
    ("+proj=aea +lat_1=-30 +lat_2=-60 +R=6371000", [180.0, 89.9]),
    ("+proj=leac +lat_1=40 +ellps=GRS80", [180.0, 89.0]),
    ("+proj=leac +south +R=6371000", [180.0, 89.0]),
    (
        "+proj=laea +lat_0=52 +lon_0=10 +x_0=4321000 +y_0=3210000 +ellps=GRS80",
        [170.0, 89.0],
    ),
    ("+proj=laea +lat_0=-35 +ellps=GRS80", [170.0, 89.0]),
    ("+proj=laea +ellps=GRS80", [170.0, 89.0]),
    ("+proj=laea +lat_0=90 +ellps=GRS80", [180.0, 89.0]),
    ("+proj=laea +lat_0=-90 +ellps=GRS80", [180.0, 89.0]),
    ("+proj=laea +lat_0=40 +a=6378137 +rf=5", [170.0, 85.0]),
    ("+proj=laea +a=6378137 +rf=5", [170.0, 85.0]),
    ("+proj=laea +lat_0=90 +a=6378137 +rf=5", [180.0, 85.0]),
    ("+proj=laea +lat_0=-90 +a=6378137 +rf=5", [180.0, 85.0]),
    ("+proj=laea +lat_0=40 +R=6371000", [170.0, 89.0]),
    ("+proj=laea +R=6371000", [170.0, 89.0]),
    ("+proj=laea +lat_0=90 +R=6371000", [180.0, 89.9]),
    ("+proj=laea +lat_0=-90 +R=6371000", [180.0, 89.9]),
    ("+proj=ups +ellps=WGS84", [180.0, 90.0]),
    ("+proj=ups +south +ellps=GRS80", [180.0, 90.0]),
    ("+proj=helmert +x=598.1 +y=73.7 +z=418.2", [180.0, 90.0]),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +convention=position_vector",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +convention=position_vector +exact",
        [180.0, 90.0],
    ),
    (
        "+proj=molobadekas +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +px=3000000 +py=1000000 +pz=5000000 +convention=position_vector",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +convention=coordinate_frame",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +convention=coordinate_frame +exact",
        [180.0, 90.0],
    ),
    (
        "+proj=molobadekas +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +px=3000000 +py=1000000 +pz=5000000 +convention=coordinate_frame",
        [180.0, 90.0],
    ),
    (
        "+proj=molobadekas +x=1 +px=3000000 +py=1000000 +pz=5000000 +convention=coordinate_frame +exact",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +rx=3000 +ry=-5000 +rz=7000 +s=1000 +exact +convention=position_vector",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +dx=0.1 +dy=-0.2 +dz=0.3 +drx=0.01 +dry=-0.02 +drz=0.03 +ds=0.4 +t_epoch=2010 +convention=position_vector",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +dx=0.1 +dy=-0.2 +dz=0.3 +drx=0.01 +dry=-0.02 +drz=0.03 +ds=0.4 +t_epoch=2010 +convention=position_vector +exact",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +dx=0.1 +dy=-0.2 +dz=0.3 +drx=0.01 +dry=-0.02 +drz=0.03 +ds=0.4 +t_epoch=2010 +convention=coordinate_frame",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=598.1 +y=73.7 +z=418.2 +rx=0.202 +ry=0.045 +rz=-2.455 +s=6.7 +dx=0.1 +dy=-0.2 +dz=0.3 +drx=0.01 +dry=-0.02 +drz=0.03 +ds=0.4 +t_epoch=2010 +convention=coordinate_frame +exact",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=1 +y=2 +z=3 +dx=0.5 +dz=-0.1 +t_epoch=2000",
        [180.0, 90.0],
    ),
    (
        "+proj=helmert +x=1 +y=2 +z=3 +ds=0.4 +t_epoch=2020",
        [180.0, 90.0],
    ),
    ("+proj=helmert +x=10 +y=20 +s=3 +theta=1000", [1e6, 1e6]),
    (
        "+proj=helmert +x=10 +y=20 +s=0.9999 +theta=-200000 +dtheta=10 +ds=0.0001 +t_epoch=2015",
        [1e6, 1e6],
    ),
    (
        "+proj=merc +ellps=bessel +towgs84=598.1,73.7,418.2,0.202,0.045,-2.455,6.7",
        [180.0, 85.0],
    ),
    (
        "+proj=longlat +ellps=clrk66 +towgs84=-8,160,176",
        [180.0, 90.0],
    ),
    ("+proj=geocent +ellps=bessel +towgs84=1,2,3", [180.0, 90.0]),
    ("+proj=longlat +ellps=bessel +towgs84=0,0,0", [180.0, 90.0]),
    (
        "+proj=cart +ellps=bessel +towgs84=598.1,73.7,418.2,0.202,0.045,-2.455,6.7",
        [180.0, 90.0],
    ),
];

/// The central meridian of a single operation in degrees.
fn center(definition: &str) -> f64 {
    let number = |key: &str| {
        let mut words = definition.split_whitespace();
        words.find_map(|word| word.strip_prefix(key)?.parse::<f64>().ok())
    };
    if definition.starts_with("+proj=pipeline") {
        return 0.0;
    }
    let zone = number("+zone=").map(|zone| 6.0 * zone - 183.0);
    zone.or_else(|| number("+lon_0=")).unwrap_or(0.0)
}

fn random_points(
    units: IoUnits,
    center: f64,
    [width, height]: [f64; 2],
    count: usize,
) -> Vec<Coord> {
    let scale = if units == IoUnits::Radians || units == IoUnits::Cartesian {
        projrs_core::DEG_TO_RAD
    } else {
        1.0
    };
    // Geocentric coordinates near the surface of the earth.
    let geocentric = (units == IoUnits::Cartesian)
        .then(|| ProjOperation::new("+proj=cart +ellps=WGS84").unwrap());
    let mut random = fractions(count as u64);
    let mut next = |size: f64| (2.0 * random.next().unwrap() - 1.0) * size;
    (0..count)
        .map(|_| {
            let point = Coord::new(
                (center + next(width)) * scale,
                next(height) * scale,
                next(5_000.0),
                2020.0 + next(20.0),
            );
            geocentric
                .as_ref()
                .map_or(point, |cart| cart.forward(point).unwrap())
        })
        .collect()
}

/// Poles, edges, and numbers that no point has.
fn special_points(units: IoUnits) -> Vec<Coord> {
    let scale = if units == IoUnits::Radians {
        projrs_core::DEG_TO_RAD
    } else {
        1.0
    };
    let horizontal: Vec<f64> = [
        0.0,
        -0.0,
        1e-12,
        45.0,
        89.999_999_999,
        90.0,
        90.000_000_000_01,
        90.1,
        179.999_999,
        180.0,
        180.1,
        360.0,
        572.9,
        573.0,
        1e9,
    ]
    .iter()
    .flat_map(|value| [value * scale, -value * scale])
    .chain([f64::NAN, f64::INFINITY, f64::NEG_INFINITY])
    .collect();
    let mut points = Vec::new();
    for x in &horizontal {
        for y in &horizontal {
            points.push(Coord::new(*x, *y, 10.0, 2020.0));
        }
    }
    for value in [f64::NAN, f64::INFINITY] {
        points.push(Coord::new(0.1, 0.2, value, 0.0));
        points.push(Coord::new(0.1, 0.2, 0.0, value));
    }
    points
}

fn cpu(operation: &ProjOperation, is_forward: bool, point: Coord) -> Result<Coord, TransformError> {
    if is_forward {
        operation.forward(point)
    } else {
        operation.inverse(point)
    }
}

fn is_metres(definition: &str) -> bool {
    definition.starts_with("+proj=geocent") && definition.contains("+towgs84")
}

/// The error of a value as a fraction of the limit.
fn difference(value: f64, expected: f64, limit: f64) -> f64 {
    if value == expected || value.is_nan() && expected.is_nan() {
        0.0
    } else if value.is_finite() && expected.is_finite() {
        (value - expected).abs() / limit.max(1e-12 * expected.abs())
    } else {
        f64::INFINITY
    }
}

fn point_difference(value: Coord, expected: Coord, units: IoUnits) -> f64 {
    let limit = match units {
        IoUnits::Radians => ANGULAR_LIMIT * projrs_core::DEG_TO_RAD,
        IoUnits::Degrees => ANGULAR_LIMIT,
        _ => LINEAR_LIMIT,
    };
    let turn = match units {
        IoUnits::Radians => std::f64::consts::TAU,
        IoUnits::Degrees => 360.0,
        _ => 0.0,
    };
    let mut x = difference(value.x, expected.x, limit);
    if turn > 0.0 {
        // The same meridian, and any meridian at a pole. Close to a pole, the error of a
        // longitude counts as the distance on the ground.
        x = x.min(difference((value.x - expected.x).abs(), turn, limit));
        x *= cos(expected.y / turn * std::f64::consts::TAU).abs();
        if (expected.y.abs() - turn / 4.0).abs() <= limit {
            x = 0.0;
        }
    }
    let y = difference(value.y, expected.y, limit);
    let z = difference(value.z, expected.z, LINEAR_LIMIT);
    [x, y, z, difference(value.t, expected.t, 1e-9)]
        .into_iter()
        .fold(0.0, f64::max)
}

pub(crate) fn statuses(device: &Device, program: &Program, points: &[Coord]) -> Vec<u32> {
    let mut statuses = Vec::new();
    let mut add = |start, part: &[u32]| {
        assert_eq!(start, statuses.len());
        statuses.extend_from_slice(part);
        Ok(())
    };
    let result = device.run(&Threads::default(), program, points, &mut add);
    result.unwrap();
    statuses
}

/// The points that the device transforms, and those that it leaves to the CPU. One of the
/// latter sends a whole batch there.
fn split(
    device: &Device,
    operation: &ProjOperation,
    is_forward: bool,
    points: &[Coord],
) -> (Vec<Coord>, Vec<Coord>) {
    let program = operation.program(is_forward).unwrap();
    let mut statuses = statuses(device, &program, points).into_iter();
    points
        .iter()
        .partition(|_| statuses.next() != Some(status::NEEDS_CPU))
}

/// Compares one direction, and returns the largest error as a fraction of the limit.
pub(crate) fn compare(
    device: &Device,
    operation: &ProjOperation,
    is_forward: bool,
    definition: &str,
    points: &[Coord],
) -> Result<f64, String> {
    let program = operation
        .program(is_forward)
        .map_err(|error| error.to_string())?;
    // As upstream, `geocent` with `+towgs84` writes geocentric coordinates in both
    // directions, although its units are angles.
    let units = if is_metres(definition) {
        IoUnits::Cartesian
    } else if is_forward {
        operation.output_units()
    } else {
        operation.input_units()
    };
    let (values, failed) = device
        .transform(&Threads::default(), &program, points)
        .map_err(|error| error.to_string())?;
    let mut errors = vec![None; points.len()];
    for (index, error) in failed {
        errors[index] = Some(error);
    }
    let mut worst = 0.0f64;
    for ((point, value), error) in points.iter().zip(values).zip(errors) {
        let size = match (cpu(operation, is_forward, *point), error) {
            (Ok(expected), None) => point_difference(value, expected, units),
            (Err(expected), Some(error)) if expected == error => 0.0,
            (expected, error) => {
                return Err(format!("{point:?}: {value:?} {error:?}, not {expected:?}"));
            }
        };
        if size > 1.0 {
            let expected = cpu(operation, is_forward, *point);
            return Err(format!(
                "{point:?}: {value:?}, not {expected:?}: {size} limits"
            ));
        }
        worst = worst.max(size);
    }
    Ok(worst)
}

#[test]
fn operations_match_the_cpu() {
    let mut problems = Vec::new();
    for device in devices() {
        for (definition, area) in CASES {
            let operation = ProjOperation::new(definition).unwrap();
            let input = random_points(operation.input_units(), center(definition), *area, POINTS);
            // Where a point lands is a good input for the way back.
            let output: Vec<_> = input
                .iter()
                .filter_map(|point| operation.forward(*point).ok())
                .collect();
            if output.len() < POINTS / 3 {
                problems.push(format!("{definition}: only {} points", output.len()));
            }
            for (is_forward, points) in [(true, input), (false, output)] {
                let (rest, left) = split(&device, &operation, is_forward, &points);
                let mut result = compare(&device, &operation, is_forward, definition, &rest);
                println!(
                    "{} {definition} forward={is_forward}: {result:?}, {} for the CPU",
                    device.info().index,
                    left.len()
                );
                if left.len() > POINTS / 500 {
                    result = Err(format!("{} for the CPU, as {:?}", left.len(), left[0]));
                }
                if let Err(problem) = result {
                    problems.push(format!(
                        "{} {definition} forward={is_forward}: {problem}",
                        device.info().index
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn special_points_match_the_cpu() {
    let mut problems = Vec::new();
    for device in devices() {
        for (definition, _) in CASES {
            let operation = ProjOperation::new(definition).unwrap();
            for is_forward in [true, false] {
                let units = if is_forward {
                    operation.input_units()
                } else {
                    operation.output_units()
                };
                let program = operation.program(is_forward).unwrap();
                let points = special_points(units);
                let statuses = statuses(&device, &program, &points);
                // One point for the CPU ends the whole batch, so they are left out.
                let points = points.iter().zip(&statuses);
                let rest: Vec<_> = points
                    .filter(|(_, status)| **status != status::NEEDS_CPU)
                    .map(|(point, _)| *point)
                    .collect();
                let left_to_cpu = statuses.len() - rest.len();
                let result = compare(&device, &operation, is_forward, definition, &rest);
                let name = format!("{} {definition} forward={is_forward}", device.info().index);
                println!("{name}: {result:?}, {left_to_cpu} for the CPU");
                // Usual points must stay on the device.
                let is_usual = |point: &Coord| point.x.abs() < 1e7 && point.y.abs() < 1e7;
                let lost = special_points(units).into_iter().zip(&statuses);
                let mut lost = lost.filter(|(p, code)| {
                    // Near the antipode of `stere`, only rounding decides where a
                    // point goes, and the CPU has to tell.
                    // At the antipode itself, a point next to it shows that.
                    let is_far = || {
                        let next = Coord::new(p.x, p.y + 1e-6, p.z, p.t);
                        [*p, next]
                            .into_iter()
                            .any(|p| match cpu(&operation, is_forward, p) {
                                Ok(value) => value.x.abs() > 1e9 || value.y.abs() > 1e9,
                                Err(_) => true,
                            })
                    };
                    let is_antipode = definition.starts_with("+proj=stere") && is_far();
                    // Near a pole or the antipode, these have an ill-conditioned step.
                    let is_equal_area = ["+proj=laea", "+proj=aea", "+proj=leac"]
                        .iter()
                        .any(|name| definition.starts_with(name));
                    let is_antipode = is_antipode
                        || is_equal_area && !is_forward && definition.contains("+rf=5")
                        || is_equal_area
                            && is_forward
                            && (p.y.abs() > 89.9 * projrs_core::DEG_TO_RAD
                                || match cpu(&operation, true, *p) {
                                    Ok(value) => hypot(value.x, value.y) > 1.2e7,
                                    Err(_) => true,
                                });
                    **code == status::NEEDS_CPU && is_usual(p) && p.t.is_finite() && !is_antipode
                });
                if let Some((point, _)) = lost.next() {
                    problems.push(format!("{name}: {point:?} was left to the CPU"));
                }
                if let Err(problem) = result {
                    problems.push(format!("{name}: {problem}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The kernels must see this themselves. A point for the CPU would hide a missing check.
#[test]
fn points_outside_the_map_fail_on_the_device() {
    for definition in [
        "+proj=aea +lat_1=29.5 +lat_2=45.5 +ellps=GRS80",
        "+proj=aea +lat_1=-30 +lat_2=-60 +a=6378137 +rf=5",
        "+proj=laea +lat_0=52 +ellps=GRS80",
        "+proj=laea +ellps=GRS80",
        "+proj=laea +lat_0=90 +R=6371000",
        "+proj=laea +lat_0=40 +R=6371000",
    ] {
        let operation = ProjOperation::new(definition).unwrap();
        let point = Coord::from_xy(3e7, 3e7);
        assert_eq!(operation.inverse(point), Err(TransformError::OutsideDomain));
        for device in devices() {
            let (rest, left) = split(&device, &operation, false, &[point]);
            assert_eq!((rest.len(), left.len()), (1, 0), "{definition}");
            let result = compare(&device, &operation, false, definition, &rest);
            assert_eq!(result, Ok(0.0), "{definition}");
        }
    }
}

/// Six chunks of a device, so that some must end before the last ones start.
#[test]
fn chunks_keep_their_order() {
    let operation = ProjOperation::new("+proj=merc +R=1").unwrap();
    let program = operation.program(true).unwrap();
    let count = 5 * (1 << 20) + 77;
    let mut points: Vec<_> = (0..count)
        .map(|index| Coord::new(f64::from(index) / f64::from(count), 0.0, 0.0, 0.0))
        .collect();
    let mut failed = vec![0, 4_095, (1 << 20) - 1, 1 << 20, 3 << 20, points.len() - 1];
    for index in &failed {
        points[*index].y = 4.0;
    }
    for device in devices() {
        let threads = Threads::default();
        let (values, failures) = device.transform(&threads, &program, &points).unwrap();
        assert_eq!(values.len(), points.len());
        assert!(
            failures
                .iter()
                .map(|failure| failure.0)
                .eq(failed.iter().copied())
        );
        for (index, (value, point)) in values.iter().zip(&points).enumerate() {
            if point.y == 0.0 {
                assert!((value.x - point.x).abs() < 1e-15, "{index}: {value:?}");
            } else {
                assert_eq!(*value, Coord::ERROR, "{index}");
            }
        }
    }
    // Everything is ready for the next batch, also one without points.
    failed.clear();
    let (values, failures) = devices()[0]
        .transform(&Threads::default(), &program, &[])
        .unwrap();
    assert_eq!((values.len(), failures.len()), (0, 0));
}
