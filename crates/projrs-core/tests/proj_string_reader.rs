//! Rules of the PROJ string reader that upstream's unit tests do not check.
//!
//! `text_samples.rs` compares many more strings with upstream's answers.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::coordinate_system::{Axis, AxisDirection};
use projrs_core::crs::Crs;
use projrs_core::parse_error::ParseErrorKind;
use projrs_core::proj_string::reader::ProjStringReader;

fn read(text: &str) -> Crs {
    match ProjStringReader::new().read(text) {
        Ok(outcome) => outcome.value,
        Err(error) => panic!("{text}: {error}"),
    }
}

fn error(text: &str) -> ParseErrorKind {
    match ProjStringReader::new().read(text) {
        Ok(_) => panic!("{text} is accepted"),
        Err(error) => error.kind(),
    }
}

#[track_caller]
fn wrong_value(text: &str, key: &str) {
    let text = format!("{text} +type=crs");
    match error(&text) {
        ParseErrorKind::InvalidParameter { key: found } => assert_eq!(found, key, "{text}"),
        other => panic!("{text}: {other}"),
    }
}

#[test]
fn wrong_values_name_their_parameter() {
    for (text, key) in [
        ("+proj=longlat +pm=nope", "pm"),
        ("+proj=longlat +ellps=nope", "ellps"),
        ("+proj=longlat +datum=nope", "datum"),
        ("+proj=merc +units=nope", "units"),
        ("+proj=merc +to_meter=0", "to_meter"),
        ("+proj=merc +vunits=nope", "vunits"),
        ("+proj=merc +axis=ab", "axis"),
        ("+proj=merc +lat_0=100", "lat_0"),
        ("+proj=merc +lon_wrap=100000", "lon_wrap"),
        ("+proj=merc +R_lat_a=100 +ellps=GRS80", "R_lat_a"),
    ] {
        wrong_value(text, key);
    }
}

#[test]
fn wrong_poles_of_rotated_projections() {
    for (pole, key) in [
        ("+o_lat_c=90 +o_lon_c=0 +o_alpha=0", "o_lat_c"),
        ("+o_lat_1=0 +o_lon_1=0 +o_lat_2=10 +o_lon_2=0", "o_lat_1"),
        ("+o_lat_1=10 +o_lon_1=0 +o_lat_2=10 +o_lon_2=5", "o_lat_2"),
    ] {
        wrong_value(&format!("+proj=ob_tran +o_proj=moll {pole}"), key);
    }
    read("+proj=ob_tran +o_proj=moll +o_lat_c=40 +o_lon_c=0 +o_alpha=0 +type=crs");
    read("+proj=ob_tran +o_proj=moll +o_lat_1=10 +o_lon_1=0 +o_lat_2=20 +o_lon_2=5 +type=crs");
}

#[test]
fn origin_of_a_topocentric_crs() {
    wrong_value("+proj=topocentric +X_0=1 +Y_0=2", "X_0");
    wrong_value("+proj=topocentric +lon_0=1", "lon_0");
}

#[test]
fn strings_that_are_not_a_crs() {
    assert_eq!(
        error("+proj=geoc +ellps=GRS80 +type=crs"),
        ParseErrorKind::NeedsCatalogOrOperation
    );
    assert_eq!(
        error("+init=epsg:4326 +type=crs"),
        ParseErrorKind::InitRulesDisabled
    );
}

#[test]
fn a_pipeline_with_one_step() {
    let pipeline = read("+proj=pipeline +type=crs +step +proj=utm +zone=31 +ellps=GRS80");
    let direct = read("+proj=utm +zone=31 +ellps=GRS80 +type=crs");
    assert_eq!(pipeline, direct);
}

#[test]
fn geoid_crs_tells_the_hub_of_the_heights() {
    let base = "+proj=longlat +ellps=bessel +pm=paris +geoidgrids=g.gtx";
    let hub = |geoid_crs: &str| {
        let Crs::Compound(crs) = read(&format!("{base} {geoid_crs} +type=crs")) else {
            panic!("not a compound CRS");
        };
        let Crs::Bound(heights) = &*crs.components()[1] else {
            panic!("not a bound CRS");
        };
        let hub = heights.hub().geodetic_crs().unwrap();
        hub.single_datum().properties().name().to_owned()
    };
    assert_eq!(hub(""), "World Geodetic System 1984");
    assert_eq!(hub("+geoid_crs=WGS84"), "World Geodetic System 1984");
    assert_eq!(
        hub("+geoid_crs=horizontal_crs"),
        "Unknown based on Bessel 1841 ellipsoid (with Greenwich prime meridian)"
    );
    wrong_value(&format!("{base} +geoid_crs=nope"), "geoid_crs");
}

#[test]
fn axes_to_the_west_and_south() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 \
         +step +proj=axisswap +order=2,-1",
    );
    let axes = crs.coordinate_system().unwrap().axes();
    let directions: Vec<_> = axes.iter().map(Axis::direction).collect();
    assert_eq!(directions, [AxisDirection::North, AxisDirection::West]);

    let crs = read("+proj=tmerc +axis=wsu +type=crs");
    let Crs::Projected(crs) = &crs else {
        panic!("not a projected CRS");
    };
    assert_eq!(crs.conversion().method().epsg_code(), Some(9808));
}

#[test]
fn other_celestial_bodies() {
    let body = |radius: &str| {
        let crs = read(&format!("+proj=longlat +R={radius} +type=crs"));
        let crs = crs.geodetic_crs().unwrap();
        crs.ellipsoid().celestial_body().to_owned()
    };
    assert_eq!(body("6371000"), "Earth");
    assert_ne!(body("6051800"), "Earth");
}

#[test]
fn every_operation_knows_its_own_parameters() {
    // These belong to one operation each, so they are kept in the conversion.
    for (text, expected) in [
        ("+proj=airy +lat_b=20 +no_cut", "lat_b"),
        ("+proj=hammer +W=0.5 +M=1", "W"),
        ("+proj=healpix +rot_xy=45", "rot_xy"),
        (
            "+proj=sch +plat_0=30 +plon_0=40 +phdg_0=50 +h_0=10",
            "Peg point latitude",
        ),
        ("+proj=isea +orient=pole", "orient"),
    ] {
        let Crs::Projected(crs) = read(&format!("{text} +ellps=GRS80 +type=crs")) else {
            panic!("not a projected CRS");
        };
        let conversion = crs.conversion();
        let names = conversion.values().iter();
        let names = names.map(|value| value.parameter.properties().name().to_owned());
        let method = conversion.method().properties().name();
        assert!(
            method.contains(expected) || names.into_iter().any(|name| name == expected),
            "{text}: {method}"
        );
    }
}

#[test]
fn zones_and_steps_that_do_not_fit() {
    for zone in ["0", "61"] {
        let text = format!("+proj=utm +zone={zone} +type=crs");
        assert!(matches!(
            error(&text),
            ParseErrorKind::Object(_) | ParseErrorKind::InvalidParameter { .. }
        ));
    }
    let inverted = "+type=crs +proj=pipeline +step +inv +proj=axisswap +order=2,1 \
                    +step +proj=krovak +axis=swu +ellps=bessel \
                    +step +proj=axisswap +order=2,1";
    assert_eq!(
        error(inverted),
        ParseErrorKind::InvalidParameter { key: "order" }
    );
}

// Upstream adds nothing to `PROJStringParser::warningList`.
#[test]
fn proj_strings_give_no_warnings() {
    for text in [
        "+proj=longlat +datum=WGS84 +type=crs",
        "+proj=longlat +ellps=GRS80 +towgs84=1,2,3 +nadgrids=foo.gsb +type=crs",
        "+proj=merc +foo +wktext +type=crs",
    ] {
        let outcome = ProjStringReader::new().read(text).unwrap();
        assert!(outcome.warnings.is_empty(), "{text}");
    }
}
