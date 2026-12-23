//! Batches: settings, threads, and GPUs.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::ffi::OsString;

use projrs::testing::builder_from_env;
use projrs::{
    Backend, BackendChoice, ComputeSettings, Context, Coord, Direction, Error, Fallback,
    Transformer,
};

const UTM: &str = "+proj=utm +zone=31 +ellps=GRS80";

fn from_env(variables: &'static [(&str, &str)]) -> Context {
    let get = |name: &str| {
        let found = variables.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| OsString::from(value))
    };
    builder_from_env(&get, None).build()
}

#[test]
fn a_wrong_variable_is_an_error() {
    let context = from_env(&[("PROJRS_COMPUTE_BACKEND", "gpu")]);
    let error = Transformer::from_operation(&context, UTM).unwrap_err();
    assert!(matches!(&error, Error::InvalidVariable(problem) if problem.value == "gpu"));
    assert_eq!(
        error.to_string(),
        "`PROJRS_COMPUTE_BACKEND` cannot be `gpu`; it must be `auto`, `cpu`, `wgpu`, `cuda`, or `rocm`"
    );
    let error = Transformer::new(&context, "EPSG:4326", "EPSG:3857").unwrap_err();
    assert!(matches!(error, Error::InvalidVariable(_)));
}

#[test]
fn variables_and_the_builder() {
    let variables = &[
        ("PROJRS_COMPUTE_BACKEND", "wgpu"),
        ("PROJRS_COMPUTE_FALLBACK", ""),
        ("PROJRS_CPU_THREADS", "2"),
    ];
    let context = from_env(variables);
    let settings = context.compute_settings().unwrap();
    assert_eq!(settings.backend, BackendChoice::Named(Backend::Wgpu));
    assert_eq!((settings.fallback, settings.cpu_threads), (None, Some(2)));
    // The builder wins, even over a wrong variable.
    let get = |name: &str| (name == "PROJRS_CPU_THREADS").then(|| OsString::from("many"));
    let builder = builder_from_env(&get, None).compute(ComputeSettings::default());
    let context = builder.build();
    assert_eq!(
        context.compute_settings().unwrap(),
        &ComputeSettings::default()
    );
}

/// A batch gives what single points give, with any backend that this build has.
#[test]
fn a_batch_gives_the_same_as_single_points() {
    let mut points: Vec<_> = (0..70_000)
        .map(|index| {
            let part = f64::from(index) / 70_000.0;
            Coord::new((part * 13.0).fract() * 0.2, part * 3.1 - 1.55, part, 0.0)
        })
        .collect();
    points[5].y = 4.0;
    points[69_999].x = f64::NAN;
    // `Auto` may leave out the GPU of this machine.
    for backend in [
        BackendChoice::Auto,
        BackendChoice::Named(Backend::Cpu),
        BackendChoice::Named(Backend::Wgpu),
    ] {
        let settings = ComputeSettings {
            backend,
            fallback: Some(Fallback::Cpu),
            ..ComputeSettings::default()
        };
        let context = Context::builder().compute(settings).build();
        let transformer = Transformer::from_operation(&context, UTM).unwrap();
        for direction in [Direction::Forward, Direction::Inverse] {
            let mut batch = points.clone();
            if direction == Direction::Inverse {
                for point in &mut batch {
                    *point = Coord::new(point.x * 5e6, point.y * 5e6, point.z, point.t);
                }
            }
            let input = batch.clone();
            let result = transformer.transform_batch(direction, &mut batch);
            assert_eq!(result.is_err(), direction == Direction::Forward);
            for (output, point) in batch.iter().zip(&input) {
                match transformer.transform(direction, *point) {
                    Ok(expected) if expected.x.is_nan() => assert!(output.x.is_nan()),
                    Ok(expected) => assert!(
                        output.distance_xyz(&expected) < 1e-5,
                        "{point:?}: {output:?}, not {expected:?}"
                    ),
                    Err(_) => assert_eq!(*output, Coord::ERROR),
                }
            }
        }
    }
}

/// `cass` has no kernel in the first set.
#[test]
fn a_named_backend_that_cannot_run_the_operation() {
    let named = ComputeSettings {
        backend: BackendChoice::Named(Backend::Wgpu),
        ..ComputeSettings::default()
    };
    let transform = |settings: ComputeSettings| {
        let context = Context::builder().compute(settings).build();
        let transformer = Transformer::from_operation(&context, "+proj=cass +ellps=GRS80").unwrap();
        let mut points = [Coord::from_xy(0.1, 0.2)];
        let result = transformer.transform_batch(Direction::Forward, &mut points);
        let expected = transformer.transform(Direction::Forward, Coord::from_xy(0.1, 0.2));
        (result, points[0], expected.unwrap())
    };
    let (result, point, _) = transform(named);
    let error = result.unwrap_err();
    assert_eq!(error.upstream_code(), 4096);
    assert_eq!(
        point,
        Coord::from_xy(0.1, 0.2),
        "an error leaves the points alone"
    );
    let (result, point, expected) = transform(ComputeSettings {
        fallback: Some(Fallback::Cpu),
        ..named
    });
    let report = result.unwrap();
    assert_eq!(report.backend, Backend::Cpu);
    assert!(report.fallback.is_some());
    assert_eq!(point, expected);
}
