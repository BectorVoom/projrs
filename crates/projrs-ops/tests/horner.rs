//! `horner`, with the values of PROJ/test/unit/gie_self_tests.cpp.

#![allow(clippy::unwrap_used)]

mod gie_points;

use gie_points::{create, error};
use projrs_core::{Coord, Operation, TransformError};
use proptest::prelude::*;

const TC32: &str = concat!(
    " +proj=horner +ellps=intl +range=500000 +fwd_origin=877605.269066,6125810.306769",
    " +inv_origin=877605.760036,6125811.281773 +deg=4 +fwd_v=6.1258112678e+06,9.99999",
    "71567e-01,1.5372750011e-10,5.9300860915e-15,2.2609497633e-19,4.3188227445e-05,2.",
    "8225130416e-10,7.8740007114e-16,-1.7453997279e-19,1.6877465415e-10,-1.1234649773",
    "e-14,-1.7042333358e-18,-7.9303467953e-15,-5.2906832535e-19,3.9984284847e-19 +fwd",
    "_u=8.7760574982e+05,9.9999752475e-01,2.8817299305e-10,5.5641310680e-15,-1.554470",
    "0949e-18,-4.1357045890e-05,4.2106213519e-11,2.8525551629e-14,-1.9107771273e-18,3",
    ".3615590093e-10,2.4380247154e-14,-2.0241230315e-18,1.2429019719e-15,5.3886155968",
    "e-19,-1.0167505000e-18 +inv_v=6.1258103208e+06,1.0000002826e+00,-1.5372762184e-1",
    "0,-5.9304261011e-15,-2.2612705361e-19,-4.3188331419e-05,-2.8225549995e-10,-7.852",
    "9116371e-16,1.7476576773e-19,-1.6875687989e-10,1.1236475299e-14,1.7042518057e-18",
    ",7.9300735257e-15,5.2881862699e-19,-3.9990736798e-19 +inv_u=8.7760527928e+05,1.0",
    "000024735e+00,-2.8817540032e-10,-5.5627059451e-15,1.5543637570e-18,4.1357152105e",
    "-05,-4.2114813612e-11,-2.8523713454e-14,1.9109017837e-18,-3.3616407783e-10,-2.43",
    "82678126e-14,2.0245020199e-18,-1.2441377565e-15,-5.3885232238e-19,1.0167203661e-",
    "18",
);

const SB: &str = concat!(
    " +proj=horner +ellps=intl +range=500000 +tolerance=0.0005 +fwd_origin=4.94690026",
    "817276e+05,6.13342113183056e+06 +inv_origin=6.19480258923588e+05,6.1325856814883",
    "7e+06 +deg=3 +fwd_c=6.13258562111350e+06,6.19480105709997e+05,9.99378966275206e-",
    "01,-2.82153291753490e-02,-2.27089979140026e-10,-1.77019590701470e-09,1.085222862",
    "74070e-14,2.11430298751604e-15 +inv_c=6.13342118787027e+06,4.94690181709311e+05,",
    "9.99824464710368e-01,2.82279070814774e-02,7.66123542220864e-11,1.78425334628927e",
    "-09,-1.05584823306400e-14,-3.32554258683744e-15",
);

const TC32_FORWARD: &str = concat!(
    " +proj=horner +ellps=intl +range=10000000 +fwd_origin=877605.269066,6125810.3067",
    "69 +deg=4 +fwd_v=6.1258112678e+06,9.9999971567e-01,1.5372750011e-10,5.9300860915",
    "e-15,2.2609497633e-19,4.3188227445e-05,2.8225130416e-10,7.8740007114e-16,-1.7453",
    "997279e-19,1.6877465415e-10,-1.1234649773e-14,-1.7042333358e-18,-7.9303467953e-1",
    "5,-5.2906832535e-19,3.9984284847e-19 +fwd_u=8.7760574982e+05,9.9999752475e-01,2.",
    "8817299305e-10,5.5641310680e-15,-1.5544700949e-18,-4.1357045890e-05,4.2106213519",
    "e-11,2.8525551629e-14,-1.9107771273e-18,3.3615590093e-10,2.4380247154e-14,-2.024",
    "1230315e-18,1.2429019719e-15,5.3886155968e-19,-1.0167505000e-18",
);

const SB_FORWARD: &str = concat!(
    " +proj=horner +ellps=intl +range=10000000 +fwd_origin=4.94690026817276e+05,6.133",
    "42113183056e+06 +deg=3 +fwd_c=6.13258562111350e+06,6.19480105709997e+05,9.993789",
    "66275206e-01,-2.82153291753490e-02,-2.27089979140026e-10,-1.77019590701470e-09,1",
    ".08522286274070e-14,2.11430298751604e-15",
);

const HATT: &str = concat!(
    " +proj=horner +ellps=bessel +fwd_origin=0.0, 0.0 +deg=2 +range=10000000 +fwd_u=3",
    "70552.68, 0.9997155, -1.08e-09, 0.0175123, 2.04e-09, 1.63e-09 +fwd_v=4511927.23,",
    " 0.9996979, 5.60e-10, -0.0174755, -1.65e-09, -6.50e-10",
);

/// `proj_xy_dist`.
fn distance(a: Coord, b: Coord) -> f64 {
    let (x, y) = (a.x - b.x, a.y - b.y);
    (x * x + y * y).sqrt()
}

/// `proj_roundtrip` with one iteration.
fn round_trip(operation: &dyn Operation, point: Coord) -> f64 {
    let back = operation
        .inverse(operation.forward(point).unwrap())
        .unwrap();
    distance(back, point)
}

// Upstream: gie_self_tests.cpp gie.horner_selftest
// Upstream: gie_self_tests.cpp gie.horner_only_fwd_selftest
#[test]
fn real_polynomials() {
    let point = Coord::from_xy(878_354.853_9, 6_125_305.424_5);
    assert!(round_trip(&create(TC32), point) <= 0.01);
    assert!(round_trip(&create(TC32_FORWARD), point) <= 0.01);
}

// Upstream: gie_self_tests.cpp gie.horner_selftest
#[test]
fn complex_polynomials() {
    let local = Coord::from_xy(495_136.854_4, 6_130_821.294_5);
    let utm = Coord::from_xy(620_000.0, 6_130_000.0);
    for definition in [SB, SB_FORWARD] {
        let operation = create(definition);
        assert!(distance(operation.forward(local).unwrap(), utm) <= 0.001);
        assert!(distance(operation.inverse(utm).unwrap(), local) <= 0.001);
        assert!(round_trip(&operation, local) <= 0.01);
    }
}

// Upstream: gie_self_tests.cpp gie.horner_only_fwd_selftest
#[test]
fn an_iterated_inverse() {
    let operation = create(HATT);
    let local = Coord::from_xy(-10_157.950, -21_121.093);
    let utm = Coord::from_xy(360_028.794, 4_490_989.862);
    assert!(distance(operation.forward(local).unwrap(), utm) <= 0.001);
    assert!(distance(operation.inverse(utm).unwrap(), local) <= 0.001);
    assert!(round_trip(&operation, local) <= 0.01);
}

#[test]
fn westings_and_southings() {
    let plain = create("proj=horner deg=1 fwd_origin=0,0 fwd_c=1,2,3,4");
    let negated = create("proj=horner deg=1 fwd_origin=0,0 fwd_c=1,2,3,4 uneg vneg");
    let point = Coord::from_xy(5.0, 7.0);
    let opposite = Coord::from_xy(-5.0, -7.0);
    assert_eq!(negated.forward(point), plain.forward(opposite));
    let back = negated.inverse(negated.forward(point).unwrap()).unwrap();
    assert!(distance(back, point) < 1e-9);
}

#[test]
fn failing_points() {
    let operation = create("proj=horner deg=1 range=10 fwd_origin=0,0 fwd_u=0,1,0 fwd_v=0,0,1");
    let far = Coord::from_xy(11.0, 0.0);
    assert_eq!(operation.forward(far), Err(TransformError::OutsideDomain));
    assert_eq!(operation.inverse(far), Err(TransformError::OutsideDomain));
    // A polynomial without terms of degree 1 cannot be solved.
    let flat = create("proj=horner deg=1 fwd_origin=0,0 fwd_u=0,0,0 fwd_v=0,0,0");
    let result = flat.inverse(Coord::from_xy(1.0, 1.0));
    assert_eq!(result, Err(TransformError::PolynomialNotConverged));
    assert_eq!(TransformError::PolynomialNotConverged.upstream_code(), 2048);
    let flat = create("proj=horner deg=1 fwd_origin=0,0 fwd_c=0,0,0,0");
    let result = flat.inverse(Coord::from_xy(1.0, 1.0));
    assert_eq!(result, Err(TransformError::PolynomialNotConverged));
}

#[test]
fn horner_errors() {
    for (definition, code) in [
        ("proj=horner", 1026),
        ("proj=horner deg=-1", 1027),
        ("proj=horner deg=10001", 1027),
        ("proj=horner deg=1", 1026),
        ("proj=horner deg=1 fwd_u=1,2,3", 1026),
        (
            "proj=horner deg=1 fwd_u=1,2 fwd_v=1,2,3 fwd_origin=0,0",
            1026,
        ),
        (
            "proj=horner deg=1 fwd_u=1;2;3 fwd_v=1,2,3 fwd_origin=0,0",
            1026,
        ),
        ("proj=horner deg=1 fwd_u=1,2,3 fwd_v=1,2,3", 1026),
        (
            "proj=horner deg=1 fwd_u=1,2,3 fwd_v=1,2,3 fwd_origin=0,0 inv_origin=0,0",
            1026,
        ),
        ("proj=horner deg=1 inv_c=1,2,3,4", 1026),
        (
            "proj=horner deg=1 fwd_c=1,2,3,4 fwd_origin=0,0 inv_c=1,2 inv_origin=0,0",
            1026,
        ),
    ] {
        assert_eq!(error(definition).upstream_code(), code, "{definition}");
    }
}

proptest! {
    #[test]
    fn horner_round_trips(x in -20_000.0..20_000.0_f64, y in -20_000.0..20_000.0_f64) {
        let operation = create(HATT);
        let point = Coord::new(x, y, 1.0, 2.0);
        let back = operation.inverse(operation.forward(point).unwrap()).unwrap();
        prop_assert!(distance(back, point) < 1e-2);
        prop_assert_eq!((back.z, back.t), (1.0, 2.0));
    }
}
