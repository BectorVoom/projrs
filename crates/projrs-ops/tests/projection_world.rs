//! Parameters and round trips for the world map projections.

#![allow(clippy::unwrap_used)]

use projrs_core::{Coord, Operation, TransformError};
use projrs_ops::{OperationError, ProjOperation};
use proptest::prelude::*;

/// Projections with an inverse everywhere, except close to the poles.
const TWO_WAY: &[&str] = &[
    "wink2",
    "mill",
    "natearth",
    "natearth2",
    "nell",
    "nell_h",
    "patterson",
    "putp2",
    "putp3",
    "putp3p",
    "putp4p",
    "putp5",
    "putp5p",
    "putp6",
    "putp6p",
    "robin",
    "kav5",
    "qua_aut",
    "mbt_s",
    "fouc",
    "tcea",
    "times",
    "tobmerc",
    "urmfps +n=0.7",
    "wag1",
    "wag2",
    "wag3 +lat_ts=20",
    "weren",
    "wink1 +lat_ts=30",
    "hammer",
    "vandg",
];

/// Projections without an inverse.
const ONE_WAY: &[&str] = &[
    "nicol",
    "rpoly",
    "tcc",
    "urm5 +n=0.9 +alpha=2 +q=4",
    "vandg2",
    "vandg3",
    "vandg4",
    "wag7",
];

fn operation(name: &str) -> ProjOperation {
    ProjOperation::new(&format!("+proj={name} +R=6371000")).unwrap()
}

#[test]
fn projections_know_their_directions() {
    for name in TWO_WAY {
        assert!(operation(name).has_inverse(), "{name}");
    }
    for name in ONE_WAY {
        let operation = operation(name);
        assert!(!operation.has_inverse(), "{name}");
        let result = operation.inverse(Coord::from_xy(1.0, 1.0));
        assert_eq!(result, Err(TransformError::NoInverse), "{name}");
        // The input is checked first, as upstream does.
        let result = operation.inverse(Coord::from_xy(f64::INFINITY, 1.0));
        assert_eq!(result, Err(TransformError::OutsideDomain), "{name}");
    }
}

#[test]
fn wrong_parameters_are_rejected() {
    for definition in [
        "+proj=urmfps +n=0",
        "+proj=urmfps +n=1.1",
        "+proj=urm5 +n=-1",
        "+proj=hammer +W=0",
        "+proj=hammer +M=0",
    ] {
        let error = ProjOperation::new(&format!("{definition} +R=1")).unwrap_err();
        assert_eq!(error.upstream_code(), 1027, "{definition}: {error:?}");
    }
    for name in ["urm5", "urmfps"] {
        let error = ProjOperation::new(&format!("+proj={name} +R=1")).unwrap_err();
        assert_eq!(error, OperationError::MissingParameter { parameter: "n" });
    }
}

#[test]
fn van_der_grinten_2_keeps_the_sign_on_the_central_meridian() {
    let operation = operation("vandg2");
    let north = operation.forward(Coord::from_xy(0.0, 0.5)).unwrap();
    let south = operation.forward(Coord::from_xy(0.0, -0.5)).unwrap();
    assert!(north.y > 0.0);
    assert_eq!((north.x, north.y), (0.0, -south.y));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn two_way_projections_round_trip(lon in -2.8..2.8_f64, lat in -1.2..1.2_f64) {
        for name in TWO_WAY {
            let operation = operation(name);
            let input = Coord::new(lon, lat, 12.0, 2020.0);
            let output = operation.inverse(operation.forward(input).unwrap()).unwrap();
            // Upstream ends the iterations of some projections at 1e-7 or less.
            prop_assert!((output.x - lon).abs() < 1e-6, "{} {:?} {:?}", name, input, output);
            prop_assert!((output.y - lat).abs() < 1e-6, "{} {:?} {:?}", name, input, output);
            prop_assert_eq!((output.z, output.t), (input.z, input.t));
        }
    }
}
