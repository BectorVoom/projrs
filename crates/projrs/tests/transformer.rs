// Upstream: PROJ/test/unit/gie_self_tests.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp

//! `Transformer`: options, the choice of operations, epochs, and axis order.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod database;

use projrs::{
    AreaOfInterest, Backend, BatchError, Context, Coord, Direction, Error, IoUnits, Operation,
    TransformError, Transformer, with_crs_type,
};

use projrs::projrs_core::user_input::UserObject;

use Direction::{Forward, Inverse};

fn context() -> Context {
    Context::builder()
        .database_path(database::database("transformer").clone())
        .build()
}

fn between(source: &str, target: &str) -> Transformer {
    Transformer::new(&context(), source, target).unwrap()
}

/// A point without a height and a time.
fn point(x: f64, y: f64) -> Coord {
    Coord::new(x, y, 0.0, f64::INFINITY)
}

#[track_caller]
fn check(
    transformer: &Transformer,
    direction: Direction,
    input: Coord,
    x: f64,
    y: f64,
    limit: f64,
) {
    let actual = transformer.transform(direction, input).unwrap();
    assert!(
        (actual.x - x).abs() <= limit && (actual.y - y).abs() <= limit,
        "{actual:?}, but expected {x} {y}"
    );
}

// Upstream: gie_self_tests.cpp gieTest.proj_create_crs_to_crs
#[test]
fn from_utm_to_utm() {
    let transformer = between("epsg:25832", "epsg:25833");
    let input = point(700_000.0, 6_000_000.0);
    let expected = (307_788.876_117_105_7, 5_999_669.303_603_763);
    check(&transformer, Forward, input, expected.0, expected.1, 1e-8);
    let source = transformer.source_crs().unwrap();
    assert_eq!(source.properties().name(), "ETRS89 / UTM zone 32N");
    between(
        "proj=utm +zone=32 +datum=WGS84",
        "proj=utm +zone=33 +datum=WGS84",
    );
}

#[test]
fn texts_that_are_no_crs() {
    let context = context();
    for (source, target) in [("invalid", "EPSG:25833"), ("EPSG:25832", "invalid")] {
        assert!(Transformer::new(&context, source, target).is_err());
    }
    let ellipsoid = Transformer::new(&context, "urn:ogc:def:ellipsoid:EPSG::7030", "EPSG:4326");
    assert!(matches!(ellipsoid, Err(Error::WrongObject { .. })));
    let crs = Transformer::from_operation(&context, "EPSG:4326");
    assert!(matches!(crs, Err(Error::WrongObject { .. })));
}

// Upstream: gie_self_tests.cpp gieTest.proj_create_crs_to_crs_EPSG_4326
// Upstream: gie_self_tests.cpp gieTest.proj_create_crs_to_crs_proj_longlat
#[test]
fn axis_order_of_the_crs() {
    let latitude_first = between("EPSG:4326", "EPSG:32631");
    check(
        &latitude_first,
        Forward,
        point(0.0, 3.0),
        500_000.0,
        0.0,
        1e-9,
    );
    let longitude_first = between("+proj=longlat +datum=WGS84", "EPSG:32631");
    check(
        &longitude_first,
        Forward,
        point(3.0, 0.0),
        500_000.0,
        0.0,
        1e-9,
    );
    let normalized = latitude_first.normalize_axis_order().unwrap();
    let operation = normalized.operations().next().unwrap();
    assert_eq!(
        operation.definition(),
        Some(
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad \
             +step +proj=utm +zone=31 +ellps=WGS84"
        )
    );
}

#[test]
fn normalized_with_several_operations() {
    let normalized = |source, target| between(source, target).normalize_axis_order().unwrap();
    let (x, y) = (1_789_912.462_647_830_4, 4_655_716.254_025_768);
    let there = normalized("EPSG:4326", "EPSG:3003");
    assert!(there.operations().len() > 1);
    assert_eq!(there.input_units(), IoUnits::Degrees);
    assert_ne!(there.output_units(), IoUnits::Degrees);
    check(&there, Forward, point(12.5, 42.0), x, y, 1e-8);
    check(&there, Inverse, point(x, y), 12.5, 42.0, 1e-8);
    let (_, operation) = there
        .transform_with_operation(Forward, point(12.5, 42.0))
        .unwrap();
    assert!(operation.is_usable());
    assert_eq!(
        operation.definition(),
        Some(
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 \
             +step +proj=cart +ellps=WGS84 +step +inv +proj=helmert +x=-104.1 +y=-49.1 +z=-9.9 \
             +rx=0.971 +ry=-2.917 +rz=0.714 +s=-11.68 +convention=position_vector +step +inv \
             +proj=cart +ellps=intl +step +proj=pop +v_3 +step +proj=tmerc +lat_0=0 +lon_0=9 \
             +k=0.9996 +x_0=1500000 +y_0=0 +ellps=intl"
        )
    );
    let back = normalized("EPSG:3003", "EPSG:4326");
    assert_eq!(back.output_units(), IoUnits::Degrees);
    check(&back, Forward, point(x, y), 12.5, 42.0, 1e-8);
}

#[test]
fn between_two_crs_objects() {
    let context = context();
    let known = between("EPSG:25832", "EPSG:25833");
    let transformer = Transformer::builder(&context)
        .between_crs(known.source_crs().unwrap(), known.target_crs().unwrap())
        .unwrap();
    let input = point(700_000.0, 6_000_000.0);
    assert_eq!(
        transformer.transform(Forward, input),
        known.transform(Forward, input)
    );
}

/// The best operation depends on the point.
// Upstream: gie_self_tests.cpp gie.proj_create_crs_to_crs_PULKOVO42_ETRS89
#[test]
fn an_operation_for_each_country() {
    let transformer = between("EPSG:4179", "EPSG:4258");
    let name = |crs: Option<&projrs_core::crs::Crs>| crs.unwrap().properties().name().to_owned();
    assert_eq!(name(transformer.source_crs()), "Pulkovo 1942(58)");
    assert_eq!(name(transformer.target_crs()), "ETRS89");
    let romania = point(45.0, 25.0);
    check(
        &transformer,
        Forward,
        romania,
        44.999_701_238,
        24.998_474_948,
        1e-9,
    );
    let (there, operation) = transformer
        .transform_with_operation(Forward, romania)
        .unwrap();
    assert_eq!(
        operation.definition(),
        Some(
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=krass +step +proj=helmert \
             +x=2.3287 +y=-147.0425 +z=-92.0802 +rx=0.3092483 +ry=-0.32482185 +rz=-0.49729934 \
             +s=5.68906266 +convention=coordinate_frame +step +inv +proj=cart +ellps=GRS80 +step \
             +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
             +order=2,1"
        )
    );
    check(&transformer, Inverse, there, 45.0, 25.0, 1e-8);
    let poland = point(52.0, 20.0);
    check(
        &transformer,
        Forward,
        poland,
        51.999_714_150,
        19.998_187_811,
        1e-9,
    );
    let (_, operation) = transformer
        .transform_with_operation(Forward, poland)
        .unwrap();
    assert_eq!(
        operation.definition(),
        Some(
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=krass +step +proj=helmert \
             +x=33.4 +y=-146.6 +z=-76.3 +rx=-0.359 +ry=-0.053 +rz=0.844 +s=-0.84 \
             +convention=position_vector +step +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
        )
    );
}

// Upstream: gie_self_tests.cpp gie.proj_create_crs_to_crs_WGS84_EGM08_to_WGS84
#[test]
fn a_guess_about_heights_says_so() {
    let transformer = between("EPSG:4326+3855", "EPSG:4979");
    assert_eq!(transformer.operations().len(), 1);
    assert_eq!(
        transformer.operations().next().unwrap().name(),
        "Transformation from EGM2008 height to WGS 84 (ballpark vertical transformation, without \
         ellipsoid height to vertical height correction)"
    );
}

/// The first operation without grids is used outside all areas.
// Upstream: gie_self_tests.cpp gie.proj_create_crs_to_crs_outside_area_of_use
#[test]
fn outside_the_area_of_use() {
    let transformer = between("EPSG:4275", "EPSG:4807");
    let expected = (64.444_444_444_444_44, 2.958_634_259_259_258);
    check(
        &transformer,
        Forward,
        point(58.0, 5.0),
        expected.0,
        expected.1,
        1e-9,
    );
}

// Upstream: gie_self_tests.cpp gie.proj_create_crs_to_crs_with_area_large
#[test]
fn an_area_of_interest() {
    let area = AreaOfInterest::new(-14.1324, 49.5614, 3.76488, 62.1463).unwrap();
    let transformer = Transformer::builder(&context())
        .area_of_interest(area.with_name("British Isles"))
        .between("EPSG:4277", "EPSG:4326")
        .unwrap();
    check(
        &transformer,
        Forward,
        point(50.0, -2.0),
        50.000_656_28,
        -2.001_339_89,
        1e-8,
    );
    assert!(AreaOfInterest::new(0.0, 50.0, 10.0, 40.0).is_err());
}

// Upstream: gie_self_tests.cpp gie.proj_create_crs_to_crs_with_longitude_outside_minus_180_180
#[test]
fn longitudes_with_another_turn() {
    let transformer = between("EPSG:4277", "EPSG:4326");
    let normalized = transformer.normalize_axis_order().unwrap();
    let there = (50.000_656_28, -2.001_339_89);
    for turn in [360.0, -360.0] {
        check(
            &transformer,
            Forward,
            point(50.0, -2.0 + turn),
            there.0,
            there.1,
            1e-8,
        );
        check(
            &transformer,
            Inverse,
            point(there.0, there.1 + turn),
            50.0,
            -2.0,
            1e-8,
        );
        check(
            &normalized,
            Forward,
            point(-2.0 + turn, 50.0),
            there.1,
            there.0,
            1e-8,
        );
        check(
            &normalized,
            Inverse,
            point(there.1 + turn, there.0),
            -2.0,
            50.0,
            1e-8,
        );
    }
}

#[test]
fn accuracy_and_ballpark_options() {
    let context = context();
    let builder = Transformer::builder(&context);
    assert!(builder.between("EPSG:4326", "EPSG:4258").is_ok());
    let accurate = builder.clone().desired_accuracy(0.05);
    assert!(matches!(
        accurate.between("EPSG:4326", "EPSG:4258"),
        Err(Error::NoOperation)
    ));
    assert!(builder.between("EPSG:4267", "EPSG:4258").is_ok());
    let without_guesses = builder.allow_ballpark(false);
    assert!(matches!(
        without_guesses.between("EPSG:4267", "EPSG:4258"),
        Err(Error::NoOperation)
    ));
}

/// The best operation needs a grid that is not there.
#[test]
fn only_the_best_operation() {
    let context = context();
    let builder = Transformer::builder(&context);
    let (local, wgs84) = ("EPSG:11378", "EPSG:4326");
    let transformer = builder.between(local, wgs84).unwrap();
    assert_eq!(
        transformer.operations().next().unwrap().name(),
        "Inverse of OSGB36 / British National Grid to Heathrow Airport Grid (1) + Inverse of \
         British National Grid + OSGB36 to WGS 84 (6)"
    );
    let back = builder.between(wgs84, local).unwrap();
    assert_eq!(
        back.operations().next().unwrap().name(),
        "Inverse of OSGB36 to WGS 84 (6) + British National Grid + OSGB36 / British National Grid \
         to Heathrow Airport Grid (1)"
    );
    let input = point(51.47, -0.45);
    let there = transformer.transform(Inverse, input).unwrap();
    check(&back, Forward, input, there.x, there.y, 1e-8);
    let only_best = builder.only_best(true);
    assert!(matches!(
        only_best.between(local, wgs84),
        Err(Error::NoOperation)
    ));
}

#[test]
fn the_epoch_of_a_crs_is_the_time() {
    let old = (-30.0, 130.0);
    let new = (-30.000_002_665_5, 129.999_998_371_2);
    let transformer = between("ITRF2014@2025.0", "GDA2020");
    check(
        &transformer,
        Forward,
        point(old.0, old.1),
        new.0,
        new.1,
        1e-10,
    );
    let normalized = transformer.normalize_axis_order().unwrap();
    check(
        &normalized,
        Forward,
        point(old.1, old.0),
        new.1,
        new.0,
        1e-10,
    );
    let back = between("GDA2020", "ITRF2014@2025.0");
    check(&back, Forward, point(new.0, new.1), old.0, old.1, 1e-10);
}

// Upstream: gie_self_tests.cpp gie.proj_create_crs_to_crs_from_pj_force_over
#[test]
fn longitudes_beyond_the_antimeridian() {
    let transformer = Transformer::builder(&context())
        .force_over(true)
        .between("EPSG:4326", "EPSG:3857")
        .unwrap();
    let (east, west) = (15_584_728.711_058_298, -24_490_287.974_520_184);
    check(&transformer, Forward, point(0.0, 140.0), east, 0.0, 1e-8);
    check(&transformer, Forward, point(0.0, -220.0), west, 0.0, 1e-8);
    check(&transformer, Inverse, point(east, 0.0), 0.0, 140.0, 1e-8);
    check(&transformer, Inverse, point(west, 0.0), 0.0, -220.0, 1e-8);
    let normalized = transformer.normalize_axis_order().unwrap();
    check(&normalized, Forward, point(-220.0, 0.0), west, 0.0, 1e-8);
    // Without the option, both are the same place.
    let usual = between("EPSG:4326", "EPSG:3857");
    check(&usual, Forward, point(0.0, -220.0), east, 0.0, 1e-8);
    // Several operations. The option does not change this projection.
    let (x, y) = (4_980_122.749_364_435, 14_467_212.882_603_768);
    for force_over in [true, false] {
        let transformer = Transformer::builder(&context())
            .force_over(force_over)
            .between("EPSG:4326", "EPSG:27700")
            .unwrap();
        assert!(transformer.operations().len() > 1);
        let normalized = transformer.normalize_axis_order().unwrap();
        for longitude in [140.0, -220.0] {
            check(&transformer, Forward, point(0.0, longitude), x, y, 1e-8);
            check(&normalized, Forward, point(longitude, 0.0), x, y, 1e-8);
        }
    }
}

// Upstream: gie_self_tests.cpp gie.proj_trans_generic
#[test]
fn one_operation_from_a_text() {
    let context = context();
    let pipeline = "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
        +xy_in=deg +xy_out=rad +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=0 +y=0 +z=0 \
        +rx=0 +ry=0 +rz=0 +s=0 +dx=0 +dy=0 +dz=0 +drx=-0.00150379 +dry=-0.00118346 \
        +drz=-0.00120716 +ds=0 +t_epoch=2020 +convention=coordinate_frame +step +inv +proj=cart \
        +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
        +order=2,1";
    let transformer = Transformer::from_operation(&context, pipeline).unwrap();
    assert!(transformer.source_crs().is_none());
    // Without a time, the motion does not count.
    check(
        &transformer,
        Forward,
        point(-60.0, 120.0),
        -60.0,
        120.0,
        1e-9,
    );
    assert!(transformer.normalize_axis_order().is_err());
    let catalog = "urn:ogc:def:coordinateOperation:EPSG::1671";
    let transformer = Transformer::from_operation(&context, catalog).unwrap();
    assert_eq!(
        transformer.operations().next().unwrap().name(),
        "ETRS89-FRA [RGF93 v1] to WGS 84 (1)"
    );
}

// Upstream: gie_self_tests.cpp gie.cart_selftest
#[test]
fn failures_in_a_batch() {
    let context = context();
    let text = "+proj=laea +lat_0=90 +R=6371000";
    let transformer = Transformer::from_operation(&context, text).unwrap();
    let good = Coord::from_xy(0.1, 0.2);
    let bad = Coord::from_xy(0.1, 5.0);
    let mut coords = [good, bad, good, bad];
    let error = transformer.transform_batch(Forward, &mut coords);
    let reason = transformer.forward(bad).unwrap_err();
    let report = transformer.transform_batch(Forward, &mut [good]).unwrap();
    assert_eq!((report.backend, &report.fallback), (Backend::Cpu, &None));
    let expected = BatchError::Points {
        failed: 2,
        reason: Some(reason),
        report: report.clone(),
    };
    assert_eq!(error, Err(expected.clone()));
    assert_eq!(expected.upstream_code(), reason.upstream_code());
    assert_eq!(coords[0], transformer.forward(good).unwrap());
    assert_eq!(coords[2], coords[0]);
    assert!(coords[1].x.is_infinite() && coords[3].x.is_infinite());
    let far_pole = Coord::from_xy(0.1, -std::f64::consts::FRAC_PI_2);
    let mixed = transformer.transform_batch(Forward, &mut [bad, far_pole, bad]);
    assert_ne!(transformer.forward(far_pole).unwrap_err(), reason);
    let expected = BatchError::Points {
        failed: 3,
        reason: None,
        report: report.clone(),
    };
    assert_eq!(mixed, Err(expected.clone()));
    assert_eq!(expected.upstream_code(), 2048);
    assert_eq!(transformer.transform_batch(Inverse, &mut []), Ok(report));
}

#[test]
fn there_and_back() {
    let context = context();
    // Radians: the distance is on the ellipsoid.
    let mercator = Transformer::from_operation(&context, "+proj=merc +ellps=GRS80").unwrap();
    let start = Coord::from_xy(0.1, 0.2);
    assert!(mercator.round_trip(Forward, 100, start).unwrap() < 1e-7);
    let metres = Coord::from_xy(1e5, 2e5);
    assert!(mercator.round_trip(Inverse, 100, metres).unwrap() < 1e-7);
    assert_eq!(mercator.round_trip(Forward, 1, Coord::NAN), Ok(0.0));
    let outside = mercator.round_trip(Forward, 1, Coord::from_xy(0.1, 5.0));
    assert_eq!(outside, Err(TransformError::InvalidCoordinate));
}

// Upstream: test_c_api.cpp CApi.proj_get_suggested_operation_for_NAD83_to_NAD83_HARN
#[test]
fn the_best_operation_can_need_a_missing_grid() {
    let transformer = Transformer::builder(&context())
        .only_best(true)
        .between("EPSG:4269", "EPSG:4152")
        .unwrap();
    let input = point(40.0, -100.0);
    let best = transformer.best_operation(Forward, input).unwrap();
    // The one for the contiguous United States.
    assert_eq!(best.name(), "NAD83 to NAD83(HARN) (47)");
    assert!(transformer.transform(Forward, input).is_err());
}

// Upstream: test_c_api.cpp CApi.proj_get_suggested_operation_with_operations_without_area_of_use
#[test]
fn an_operation_without_an_area_of_use_fits_every_point() {
    let transformer = between("EPSG:6317", "EPSG:6318");
    let input = Coord::new(-463_930.0, -4_414_006.0, 4_562_247.0, f64::INFINITY);
    assert!(transformer.best_operation(Forward, input).is_some());
}

// Upstream: test_c_api.cpp CApi.proj_create_operations
#[test]
fn the_best_operation_from_nad27() {
    let transformer = Transformer::builder(&context())
        .only_best(true)
        .between("EPSG:4267", "EPSG:4269")
        .unwrap();
    let best = transformer.best_operation(Forward, point(40.0, -100.0));
    // The one for the USA with the grids of NADCON5.
    assert_eq!(best.unwrap().name(), "NAD27 to NAD83 (7)");
}

#[test]
fn planned_operations_name_their_missing_grids() {
    let context = context();
    let builder = Transformer::builder(&context);
    let crs = |code: &str| match context.create_from_user_input(code).unwrap() {
        UserObject::Crs(crs) => crs,
        other => unreachable!("{code} is no CRS: {other:?}"),
    };
    let (nad27, nad83) = (crs("EPSG:4267"), crs("EPSG:4269"));
    let operations = builder.planned_operations(&nad27, &nad83).unwrap();
    let missing = operations.iter().find(|one| !one.is_usable()).unwrap();
    assert!(!missing.missing_grids(&context).is_empty());

    let found = builder
        .between_crs_at((&nad27, None), (&nad83, None))
        .unwrap();
    assert!(found.operations().len() > 0);
}

#[test]
fn a_proj_string_of_a_crs_gets_its_type() {
    assert_eq!(with_crs_type("+proj=longlat"), "+proj=longlat +type=crs");
    assert_eq!(with_crs_type("EPSG:4326"), "EPSG:4326");
}
