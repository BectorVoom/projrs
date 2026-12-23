//! Upstream's tests for CRSs from PROJ strings.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::CoreError;
use projrs_core::conversion::{Conversion, OperationMethod};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem};
use projrs_core::crs::{Crs, CrsKind, ProjectedCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum};
use projrs_core::metadata::Identifier;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};

fn read(text: &str) -> Crs {
    match ProjStringReader::new().read(text) {
        Ok(outcome) => outcome.value,
        Err(error) => panic!("{text}: {error}"),
    }
}

fn read_wkt(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

fn proj(crs: &Crs, convention: ProjConvention) -> String {
    let options = ProjStringOptions::new().with_convention(convention);
    crs.to_proj_string(&options).unwrap()
}

fn proj4(crs: &Crs) -> String {
    proj(crs, ProjConvention::Proj4)
}

fn proj5(crs: &Crs) -> String {
    proj(crs, ProjConvention::Proj5)
}

#[track_caller]
fn refuse_proj4(crs: &Crs) {
    let options = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
    assert!(matches!(
        crs.to_proj_string(&options),
        Err(CoreError::CannotExport { .. })
    ));
}

fn refuse(text: &str) {
    assert!(ProjStringReader::new().read(text).is_err(), "{text}");
}

fn write(crs: &Crs, options: &WktOptions) -> String {
    crs.to_wkt(options).unwrap()
}

/// Writes a CRS without the identifiers that only the outermost object has.
/// Upstream's tests do so with `simulCurNodeHasId`.
fn write_inside(crs: &Crs, options: &WktOptions) -> String {
    if matches!(crs, Crs::Bound(_)) {
        // A bound CRS has no identifier that the writer would see.
        return without_ids(&write(crs, options));
    }
    let text = write(&crs.with_id(Identifier::new("INNER", 1)), options);
    let id = if text.contains('\n') {
        ",\n    ID[\"INNER\",1]"
    } else {
        ",ID[\"INNER\",1]"
    };
    text.replace(id, "")
}

/// Removes all `ID[..]` nodes. Their values hold no brackets.
fn without_ids(text: &str) -> String {
    let mut parts = text.split("ID[");
    let mut result = parts.next().unwrap().to_owned();
    for part in parts {
        result.truncate(result.trim_end().trim_end_matches(',').len());
        result.push_str(part.split_once(']').unwrap().1);
    }
    result
}

const fn options() -> WktOptions {
    WktOptions::new(WktVersion::Wkt2_2015)
}

fn wkt(crs: &Crs) -> String {
    write(crs, &options())
}

fn wkt_inside(crs: &Crs) -> String {
    write_inside(crs, &options())
}

fn line_inside(crs: &Crs) -> String {
    write_inside(crs, &options().with_multi_line(false))
}

fn wkt_2019(crs: &Crs) -> String {
    write(crs, &WktOptions::new(WktVersion::Wkt2_2019))
}

fn wkt1(crs: &Crs) -> String {
    write(crs, &WktOptions::new(WktVersion::Wkt1Gdal))
}

#[track_caller]
fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{text}\ndoes not contain\n{part}");
}

#[track_caller]
fn lacks(text: &str, part: &str) {
    assert!(!text.contains(part), "{text}\ncontains\n{part}");
}

#[track_caller]
fn is_kind(crs: &Crs, kind: CrsKind) {
    assert_eq!(crs.kind(), kind);
}

#[track_caller]
fn assert_near(value: f64, expected: f64) {
    assert!((value - expected).abs() <= 1e-14, "{value} {expected}");
}

fn datum(crs: &Crs) -> Arc<GeodeticDatum> {
    crs.geodetic_crs().unwrap().single_datum()
}

fn ellipsoid(crs: &Crs) -> EllipsoidDefinition {
    datum(crs).ellipsoid().clone()
}

fn semi_major_axis(crs: &Crs) -> f64 {
    ellipsoid(crs).semi_major_axis().si_value()
}

fn inverse_flattening(crs: &Crs) -> f64 {
    ellipsoid(crs).computed_inverse_flattening()
}

fn method(crs: &Crs) -> &OperationMethod {
    match crs {
        Crs::Projected(crs) => crs.conversion().method(),
        _ => panic!("not a projected CRS"),
    }
}

/// Angles of 0, then a false easting and northing of 0.
fn method_values(angles: usize) -> Vec<Measure> {
    let mut values = vec![Measure::new(0.0, UnitOfMeasure::DEGREE); angles];
    values.extend([0.0; 2].map(|value| Measure::new(value, UnitOfMeasure::METRE)));
    values
}

// Upstream: test_io.cpp io.projparse_longlat
#[test]
fn longlat() {
    let crs = read("+proj=longlat +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt(&crs),
        r#"GEODCRS["unknown",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]],
        ID["EPSG",6326]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#
    );
    let crs = read("+proj=longlat +datum=WGS84 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt(&crs),
        r#"GEODCRS["unknown",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]],
        ID["EPSG",6326]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_datum_NAD83
#[test]
fn longlat_datum_nad83() {
    let crs = read("+proj=longlat +datum=NAD83 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt(&crs),
        r#"GEODCRS["unknown",
    DATUM["North American Datum 1983",
        ELLIPSOID["GRS 1980",6378137,298.257222101,
            LENGTHUNIT["metre",1]],
        ID["EPSG",6269]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_datum_NAD27
#[test]
fn longlat_datum_nad27() {
    let crs = read("+proj=longlat +datum=NAD27 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt(&crs),
        r#"GEODCRS["unknown",
    DATUM["North American Datum 1927",
        ELLIPSOID["Clarke 1866",6378206.4,294.978698213898,
            LENGTHUNIT["metre",1]],
        ID["EPSG",6267]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_datum_other
#[test]
fn longlat_datum_other() {
    let crs = read("+proj=longlat +datum=carthage +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt(&crs),
        r#"GEODCRS["unknown",
    DATUM["Carthage",
        ELLIPSOID["Clarke 1880 (IGN)",6378249.2,293.4660213,
            LENGTHUNIT["metre",1]],
        ID["EPSG",6223]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_ellps_WGS84
#[test]
fn longlat_ellps_wgs84() {
    let crs = read("+proj=longlat +ellps=WGS84 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["Unknown based on WGS 84 ellipsoid",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_ellps_GRS80
#[test]
fn longlat_ellps_grs80() {
    let crs = read("+proj=longlat +ellps=GRS80 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["Unknown based on GRS 1980 ellipsoid",
        ELLIPSOID["GRS 1980",6378137,298.257222101,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_a_b
#[test]
fn longlat_a_b() {
    let crs = read("+proj=longlat +a=2 +b=1.5 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["unknown",
        ELLIPSOID["unknown",2,4,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Reference meridian",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
    assert_eq!(ellipsoid(&crs).celestial_body(), "Non-Earth body");
}

// Upstream: test_io.cpp io.projparse_longlat_a_rf_WGS84
#[test]
fn longlat_a_rf_wgs84() {
    let crs = read("+proj=longlat +a=6378137 +rf=298.257223563 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["Unknown based on WGS 84 ellipsoid",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
    assert_eq!(ellipsoid(&crs).celestial_body(), "Earth");
}

// Upstream: test_io.cpp io.projparse_longlat_a_rf
#[test]
fn longlat_a_rf() {
    let crs = read("+proj=longlat +a=2 +rf=4 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["unknown",
        ELLIPSOID["unknown",2,4,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Reference meridian",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_a_f_zero
#[test]
fn longlat_a_f_zero() {
    let crs = read("+proj=longlat +a=2 +f=0 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["unknown",
        ELLIPSOID["unknown",2,0,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Reference meridian",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_a_f_non_zero
#[test]
fn longlat_a_f_non_zero() {
    let crs = read("+proj=longlat +a=2 +f=0.5 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(semi_major_axis(&crs), 2.0);
    assert_near(inverse_flattening(&crs), 2.0);
}

// Upstream: test_io.cpp io.projparse_longlat_a_e
#[test]
fn longlat_a_e() {
    let crs = read("+proj=longlat +a=2 +e=0.5 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(semi_major_axis(&crs), 2.0);
    assert_near(inverse_flattening(&crs), 7.46410161513775);
}

// Upstream: test_io.cpp io.projparse_longlat_a_es
#[test]
fn longlat_a_es() {
    let crs = read("+proj=longlat +a=2 +es=0.5 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(semi_major_axis(&crs), 2.0);
    assert_near(inverse_flattening(&crs), 3.414213562373096);
}

// Upstream: test_io.cpp io.projparse_longlat_R
#[test]
fn longlat_r() {
    let crs = read("+proj=longlat +R=2 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert!(ellipsoid(&crs).is_sphere());
    assert_eq!(semi_major_axis(&crs), 2.0);
}

// Upstream: test_io.cpp io.projparse_longlat_a
#[test]
fn longlat_a() {
    let crs = read("+proj=longlat +a=2 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert!(ellipsoid(&crs).is_sphere());
    assert_eq!(semi_major_axis(&crs), 2.0);
}

// Upstream: test_io.cpp io.projparse_longlat_a_override_ellps
#[test]
fn longlat_a_override_ellps() {
    let crs = read("+proj=longlat +a=2 +ellps=WGS84 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert!(!ellipsoid(&crs).is_sphere());
    assert_eq!(semi_major_axis(&crs), 2.0);
    assert_near(inverse_flattening(&crs), 298.257223563);
}

// Upstream: test_io.cpp io.projparse_longlat_pm_paris
#[test]
fn longlat_pm_paris() {
    let crs = read("+proj=longlat +pm=paris +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["Unknown based on WGS 84 ellipsoid",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Paris",2.5969213,
        ANGLEUNIT["grad",0.015707963267949]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_pm_ferro
#[test]
fn longlat_pm_ferro() {
    let crs = read("+proj=longlat +ellps=bessel +pm=ferro +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["Unknown based on Bessel 1841 ellipsoid",
        ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Ferro",-17.6666666666667,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_pm_numeric
#[test]
fn longlat_pm_numeric() {
    let crs = read("+proj=longlat +pm=2.5 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        wkt_inside(&crs),
        r#"GEODCRS["unknown",
    DATUM["Unknown based on WGS 84 ellipsoid",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["unknown",2.5,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["longitude",east,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["latitude",north,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_longlat_pm_overriding_datum
#[test]
fn longlat_pm_overriding_datum() {
    let crs = read("+proj=longlat +datum=WGS84 +pm=ferro +type=crs");
    let datum = datum(&crs);
    assert_eq!(
        datum.properties().name(),
        "Unknown based on WGS 84 ellipsoid"
    );
    assert_eq!(datum.prime_meridian().properties().name(), "Ferro");
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_complex
#[test]
fn longlat_complex() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=longlat +ellps=clrk80ign +pm=paris \
     +step +proj=unitconvert +xy_in=rad +xy_out=grad +step +proj=axisswap +order=2,1",
    );
    is_kind(&crs, CrsKind::Geodetic);
    let grads = CoordinateSystem::latitude_longitude(UnitOfMeasure::GRAD);
    assert_eq!(crs.coordinate_system(), Some(&grads));
}

// Upstream: test_io.cpp io.projparse_longlat_towgs84_3_terms
#[test]
fn longlat_towgs84_3_terms() {
    let crs = read("+proj=longlat +ellps=GRS80 +towgs84=1.2,2,3 +type=crs");
    is_kind(&crs, CrsKind::Bound);
    contains(&wkt_inside(&crs), r#"METHOD["Geocentric translations"#);
    contains(&wkt_inside(&crs), r#"PARAMETER["X-axis translation",1.2"#);
    contains(&wkt_inside(&crs), r#"PARAMETER["Y-axis translation",2"#);
    contains(&wkt_inside(&crs), r#"PARAMETER["Z-axis translation",3"#);
    assert_eq!(
        proj4(&crs),
        "+proj=longlat +ellps=GRS80 +towgs84=1.2,2,3,0,0,0,0 +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_longlat_towgs84_7_terms
#[test]
fn longlat_towgs84_7_terms() {
    let crs = read("+proj=longlat +ellps=GRS80 +towgs84=1.2,2,3,4,5,6,7 +type=crs");
    is_kind(&crs, CrsKind::Bound);
    contains(
        &wkt_inside(&crs),
        r#"METHOD["Position Vector transformation"#,
    );
    contains(&wkt_inside(&crs), r#"PARAMETER["X-axis translation",1.2"#);
    contains(&wkt_inside(&crs), r#"PARAMETER["Y-axis translation",2"#);
    contains(&wkt_inside(&crs), r#"PARAMETER["Z-axis translation",3"#);
    contains(
        &wkt_inside(&crs),
        r#"PARAMETER["Scale difference",1.000007"#,
    );
    assert_eq!(
        proj4(&crs),
        "+proj=longlat +ellps=GRS80 +towgs84=1.2,2,3,4,5,6,7 +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_longlat_nadgrids
#[test]
fn longlat_nadgrids() {
    let crs = read("+proj=longlat +ellps=GRS80 +nadgrids=foo.gsb +type=crs");
    is_kind(&crs, CrsKind::Bound);
    contains(&wkt_inside(&crs), r#"METHOD["NTv2""#);
    contains(
        &wkt_inside(&crs),
        r#"PARAMETERFILE["Latitude and longitude difference file","foo.gsb"]"#,
    );
    assert_eq!(
        proj4(&crs),
        "+proj=longlat +ellps=GRS80 +nadgrids=foo.gsb +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_longlat_nadgrids_towgs84_ignored
#[test]
fn longlat_nadgrids_towgs84_ignored() {
    let crs = read("+proj=longlat +ellps=GRS80 +towgs84=1,2,3 +nadgrids=foo.gsb +type=crs");
    let Crs::Bound(bound) = &crs else {
        panic!("not a bound CRS");
    };
    is_kind(bound.base(), CrsKind::Geodetic);
    assert_eq!(bound.transformation().nadgrids(), Some("foo.gsb"));
}

// Upstream: test_io.cpp io.projparse_longlat_geoidgrids
#[test]
fn longlat_geoidgrids() {
    let crs = read("+proj=longlat +ellps=GRS80 +geoidgrids=foo.gtx +type=crs");
    is_kind(&crs, CrsKind::Compound);
    contains(
        &wkt_inside(&crs),
        r#"ABRIDGEDTRANSFORMATION["unknown to WGS 84 ellipsoidal height""#,
    );
    contains(
        &wkt_inside(&crs),
        r#"PARAMETERFILE["Geoid (height correction) model file","foo.gtx"]"#,
    );
    assert_eq!(
        proj4(&crs),
        "+proj=longlat +ellps=GRS80 +geoidgrids=foo.gtx +geoid_crs=WGS84 +vunits=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_longlat_geoidgrids_vunits
#[test]
fn longlat_geoidgrids_vunits() {
    let crs = read("+proj=longlat +ellps=GRS80 +geoidgrids=foo.gtx +vunits=ft +type=crs");
    is_kind(&crs, CrsKind::Compound);
    contains(
        &line_inside(&crs),
        r#"AXIS["gravity-related height (H)",up,LENGTHUNIT["foot",0.3048]"#,
    );
}

// Upstream: test_io.cpp io.projparse_longlat_vunits
#[test]
fn longlat_vunits() {
    let crs = read("+proj=longlat +ellps=GRS80 +vunits=ft +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    contains(
        &line_inside(&crs),
        r#"AXIS["ellipsoidal height (h)",up,ORDER[3],LENGTHUNIT["foot",0.3048]"#,
    );
}

// Upstream: test_io.cpp io.projparse_vunits
#[test]
fn vunits() {
    let crs = read("+vunits=ft +type=crs");
    is_kind(&crs, CrsKind::Vertical);
    assert_eq!(proj5(&crs), "+vunits=ft +no_defs +type=crs");
}

// Upstream: test_io.cpp io.projparse_vto_meter
#[test]
fn vto_meter() {
    let crs = read("+vto_meter=2 +type=crs");
    is_kind(&crs, CrsKind::Vertical);
    assert_eq!(proj5(&crs), "+vto_meter=2 +no_defs +type=crs");
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_axis_enu
#[test]
fn longlat_axis_enu() {
    let crs = read("+proj=longlat +ellps=GRS80 +axis=enu +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    contains(&line_inside(&crs), r#"AXIS["longitude",east,ORDER[1]"#);
    contains(&line_inside(&crs), r#"AXIS["latitude",north,ORDER[2]"#);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_axis_neu
#[test]
fn longlat_axis_neu() {
    let crs = read("+proj=longlat +ellps=GRS80 +axis=neu +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    contains(&line_inside(&crs), r#"AXIS["latitude",north,ORDER[1]"#);
    contains(&line_inside(&crs), r#"AXIS["longitude",east,ORDER[2]"#);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_axis_swu
#[test]
fn longlat_axis_swu() {
    let crs = read("+proj=longlat +ellps=GRS80 +axis=swu +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    contains(&line_inside(&crs), r#"AXIS["latitude",south,ORDER[1]"#);
    contains(&line_inside(&crs), r#"AXIS["longitude",west,ORDER[2]"#);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_unitconvert_deg
#[test]
fn longlat_unitconvert_deg() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=deg",
    );
    is_kind(&crs, CrsKind::Geodetic);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_unitconvert_grad
#[test]
fn longlat_unitconvert_grad() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=grad",
    );
    is_kind(&crs, CrsKind::Geodetic);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_unitconvert_rad
#[test]
fn longlat_unitconvert_rad() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=rad",
    );
    is_kind(&crs, CrsKind::Geodetic);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_longlat_axisswap
#[test]
fn longlat_axisswap() {
    let directions = [
        ("1", AxisDirection::East),
        ("-1", AxisDirection::West),
        ("2", AxisDirection::North),
        ("-2", AxisDirection::South),
    ];
    for (first, first_direction) in directions {
        for (second, second_direction) in directions {
            if first.ends_with('1') == second.ends_with('1') {
                continue;
            }
            let crs = read(&format!(
                "+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 \
             +step +proj=axisswap +order={first},{second}"
            ));
            let axes = crs.coordinate_system().unwrap().axes();
            let found: Vec<_> = axes.iter().map(Axis::direction).collect();
            assert_eq!(found, [first_direction, second_direction]);
        }
    }
}

// Upstream: test_io.cpp io.projparse_tmerc
#[test]
fn tmerc() {
    let crs = read("+proj=tmerc +x_0=1 +lat_0=1 +k_0=2 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        wkt_inside(&crs),
        r#"PROJCRS["unknown",
    BASEGEODCRS["unknown",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",1,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",2,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",1,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_tmerc_south_oriented
#[test]
fn tmerc_south_oriented() {
    let crs = read("+proj=tmerc +axis=wsu +x_0=1 +lat_0=1 +k_0=2 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        wkt_inside(&crs),
        r#"PROJCRS["unknown",
    BASEGEODCRS["unknown",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Transverse Mercator (South Orientated)",
            ID["EPSG",9808]],
        PARAMETER["Latitude of natural origin",1,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",2,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",1,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["westing",west,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["southing",south,
            ORDER[2],
            LENGTHUNIT["metre",1]]]"#
    );
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=tmerc +x_0=1 +lat_0=1 +k_0=2 +step +proj=axisswap +order=-1,-2",
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        method(&crs).properties().name(),
        "Transverse Mercator (South Orientated)"
    );
}

// Upstream: test_io.cpp io.projparse_lcc_as_lcc1sp
#[test]
fn lcc_as_lcc1sp() {
    let crs = read("+proj=lcc +lat_0=45 +lat_1=45 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), "Lambert Conic Conformal (1SP)");
}

// Upstream: test_io.cpp io.projparse_lcc_as_lcc1sp_variant_b
#[test]
fn lcc_as_lcc1sp_variant_b() {
    let crs = read("+proj=lcc +lat_0=45 +lat_1=46 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        "Lambert Conic Conformal (1SP variant B)",
    );
}

// Upstream: test_io.cpp io.projparse_lcc_as_lcc2sp
#[test]
fn lcc_as_lcc2sp() {
    let crs = read("+proj=lcc +lat_0=45 +lat_1=46 +lat_2=44 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), "Lambert Conic Conformal (2SP)");
}

// Upstream: test_io.cpp io.projparse_lcc_as_lcc2sp_michigan
#[test]
fn lcc_as_lcc2sp_michigan() {
    let crs = read("+proj=lcc +lat_0=45 +lat_1=46 +lat_2=44 +k_0=1.02 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), "Lambert Conic Conformal (2SP Michigan)");
}

// Upstream: test_io.cpp io.projparse_aeqd_guam
#[test]
fn aeqd_guam() {
    let crs = read("+proj=aeqd +guam +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), "Guam Projection");
}

// Upstream: test_io.cpp io.projparse_cea_spherical
#[test]
fn cea_spherical() {
    let input = "+proj=cea +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +R=6371228 +units=m +no_defs +type=crs";
    let crs = read(input);
    assert_eq!(method(&crs).epsg_code(), Some(9834));
    let Crs::Projected(projected) = &crs else {
        panic!("not a projected CRS");
    };
    // The method for an ellipsoid means the same on a sphere.
    let values = method_values(2);
    let conversion = Conversion::from_method_code(ObjectProperties::default(), 9835, values);
    let other: Crs = ProjectedCrs::new(
        ObjectProperties::default(),
        Arc::clone(projected.base()),
        conversion.unwrap(),
        projected.coordinate_system().clone(),
    )
    .unwrap()
    .into();
    assert_eq!(method(&other).epsg_code(), Some(9835));
    assert!(crs.is_equivalent_to(&other, Criterion::Equivalent, None));
    assert!(other.is_equivalent_to(&crs, Criterion::Equivalent, None));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_cea_spherical_on_ellipsoid
#[test]
fn cea_spherical_on_ellipsoid() {
    let input =
        "+proj=cea +R_A +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(9834));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_cea_ellipsoidal
#[test]
fn cea_ellipsoidal() {
    let crs = read("+proj=cea +ellps=GRS80 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Lambert Cylindrical Equal Area",ID["EPSG",9835]]"#,
    );
}

// Upstream: test_io.cpp io.projparse_cea_ellipsoidal_with_k_0
#[test]
fn cea_ellipsoidal_with_k_0() {
    let crs = read("+proj=cea +ellps=GRS80 +k_0=0.99 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"PARAMETER["Latitude of 1st standard parallel",8.1365"#,
    );
}

// Upstream: test_io.cpp io.projparse_merc_spherical_on_ellipsoid
#[test]
fn merc_spherical_on_ellipsoid() {
    let input =
        "+proj=merc +R_C +lat_0=1 +lon_0=2 +x_0=3 +y_0=4 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(1026));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_geos_sweep_x
#[test]
fn geos_sweep_x() {
    let crs = read("+proj=geos +sweep=x +h=1 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), "Geostationary Satellite (Sweep X)");
}

// Upstream: test_io.cpp io.projparse_geos_sweep_y
#[test]
fn geos_sweep_y() {
    let crs = read("+proj=geos +h=1 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), "Geostationary Satellite (Sweep Y)");
}

// Upstream: test_io.cpp io.projparse_omerc_nouoff
#[test]
fn omerc_nouoff() {
    let crs = read("+proj=omerc +no_uoff +alpha=2 +gamma=3 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Hotine Oblique Mercator (variant A)",ID["EPSG",9812]]"#,
    );
    contains(
        &line_inside(&crs),
        r#"PARAMETER["Azimuth at projection centre",2"#,
    );
    contains(
        &line_inside(&crs),
        r#"PARAMETER["Angle from Rectified to Skew Grid",3"#,
    );
}

// Upstream: test_io.cpp io.projparse_omerc_tpno
#[test]
fn omerc_tpno() {
    let crs = read("+proj=omerc +lat_1=1 +lat_2=2 +lon_1=3 +lon_2=4 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Hotine Oblique Mercator Two Point Natural Origin"]"#,
    );
}

// Upstream: test_io.cpp io.projparse_omerc_variant_b
#[test]
fn omerc_variant_b() {
    let crs = read("+proj=omerc +alpha=2 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Hotine Oblique Mercator (variant B)",ID["EPSG",9815]]"#,
    );
    contains(
        &line_inside(&crs),
        r#"PARAMETER["Angle from Rectified to Skew Grid",2"#,
    );
}

// Upstream: test_io.cpp io.projparse_somerc
#[test]
fn somerc() {
    let crs = read("+proj=somerc +lat_0=1 +lon_0=2 +k_0=3 +x_0=4 +y_0=5 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Hotine Oblique Mercator (variant B)",ID["EPSG",9815]]"#,
    );
    contains(&line_inside(&crs), r#""Latitude of projection centre",1"#);
    contains(&line_inside(&crs), r#""Longitude of projection centre",2"#);
    contains(
        &line_inside(&crs),
        r#""Scale factor at projection centre",3"#,
    );
    contains(&line_inside(&crs), r#""Azimuth at projection centre",90"#);
    contains(
        &line_inside(&crs),
        r#""Angle from Rectified to Skew Grid",90"#,
    );
    contains(&line_inside(&crs), r#""Easting at projection centre",4"#);
    contains(&line_inside(&crs), r#""Northing at projection centre",5"#);
    lacks(&wkt1(&crs), "EXTENSION");
}

// Upstream: test_io.cpp io.projparse_krovak
#[test]
fn krovak() {
    let crs = read("+proj=krovak +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Krovak (North Orientated)",ID["EPSG",1041]]"#,
    );
}

// Upstream: test_io.cpp io.projparse_krovak_axis_swu
#[test]
fn krovak_axis_swu() {
    let crs = read("+proj=krovak +axis=swu +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), r#"METHOD["Krovak",ID["EPSG",9819]]"#);
}

// Upstream: test_io.cpp io.projparse_krovak_czech
#[test]
fn krovak_czech() {
    let crs = read("+proj=krovak +czech +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), r#"METHOD["Krovak",ID["EPSG",9819]]"#);
    contains(&line_inside(&crs), r#",AXIS["westing",west,ORDER[1]"#);
    contains(&line_inside(&crs), r#",AXIS["southing",south,ORDER[2]"#);
    assert_eq!(
        proj5(&crs),
        "+proj=krovak +czech +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_krovak_modified
#[test]
fn krovak_modified() {
    let crs = read("+proj=mod_krovak +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Krovak Modified (North Orientated)",ID["EPSG",1043]]"#,
    );
}

// Upstream: test_io.cpp io.projparse_krovak_modified_axis_swu
#[test]
fn krovak_modified_axis_swu() {
    let crs = read("+proj=mod_krovak +axis=swu +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Krovak Modified",ID["EPSG",1042]]"#,
    );
}

// Upstream: test_io.cpp io.projparse_krovak_modified_czech
#[test]
fn krovak_modified_czech() {
    let crs = read("+proj=mod_krovak +czech +x_0=5000000 +y_0=5000000 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Krovak Modified",ID["EPSG",1042]]"#,
    );
    contains(&line_inside(&crs), r#",AXIS["westing",west,ORDER[1]"#);
    contains(&line_inside(&crs), r#",AXIS["southing",south,ORDER[2]"#);
    assert_eq!(
        proj5(&crs),
        "+proj=mod_krovak +czech +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 +k=0.9999 +x_0=5000000 +y_0=5000000 +ellps=bessel +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_etmerc
#[test]
fn etmerc() {
    let crs = read("+proj=etmerc +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Transverse Mercator",ID["EPSG",9807]]"#,
    );
    lacks(&wkt1(&crs), r#"EXTENSION["PROJ4""#);
    assert_eq!(
        proj4(&crs),
        "+proj=tmerc +lat_0=0 +lon_0=0 +k=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_tmerc_approx
#[test]
fn tmerc_approx() {
    let crs = read("+proj=tmerc +approx +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Transverse Mercator",ID["EPSG",9807]]"#,
    );
    assert!(method(&crs).is_approx());
    assert_eq!(
        proj4(&crs),
        "+proj=tmerc +approx +lat_0=0 +lon_0=0 +k=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
    contains(
        &wkt1(&crs),
        r#"EXTENSION["PROJ4","+proj=tmerc +approx +lat_0=0 +lon_0=0 +k=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs"]"#,
    );
}

// Upstream: test_io.cpp io.projparse_merc_variant_B
#[test]
fn merc_variant_b() {
    let crs = read("+proj=merc +lat_ts=1 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Mercator (variant B)",ID["EPSG",9805]]"#,
    );
    contains(
        &line_inside(&crs),
        r#"PARAMETER["Latitude of 1st standard parallel",1"#,
    );
}

// Upstream: test_io.cpp io.projparse_merc_google_mercator
#[test]
fn merc_google_mercator() {
    let input = "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 +units=m +nadgrids=@null +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Popular Visualisation Pseudo Mercator",ID["EPSG",1024]"#,
    );
    contains(&line_inside(&crs), r#"DATUM["World Geodetic System 1984""#);
    assert_eq!(proj5(&crs).replace(" +wktext", ""), input);
}

// Upstream: test_io.cpp io.projparse_merc_google_mercator_non_metre_unit
#[test]
fn merc_google_mercator_non_metre_unit() {
    let input = "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 +units=ft +nadgrids=@null +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        crs.properties().name(),
        "WGS 84 / Pseudo-Mercator (unit ft)"
    );
    assert_eq!(
        method(&crs).properties().name(),
        "Popular Visualisation Pseudo Mercator"
    );
    assert_eq!(
        wkt_2019(&crs),
        r#"PROJCRS["WGS 84 / Pseudo-Mercator (unit ft)",
    BASEGEOGCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",4326]],
    CONVERSION["unknown",
        METHOD["Popular Visualisation Pseudo Mercator",
            ID["EPSG",1024]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["foot",0.3048,
                ID["EPSG",9002]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["foot",0.3048,
                ID["EPSG",9002]]]]"#
    );
    let from_wkt = read_wkt(&wkt_2019(&crs));
    assert!(crs.is_equivalent_to(&from_wkt, Criterion::Equivalent, None));
    assert_eq!(proj5(&crs).replace(" +wktext", ""), input);
}

// Upstream: test_io.cpp io.projparse_merc_not_quite_google_mercator
#[test]
fn merc_not_quite_google_mercator() {
    let input = "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=10 +x_0=0 +y_0=0 +k=1 +units=m +nadgrids=@null +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Popular Visualisation Pseudo Mercator",ID["EPSG",1024]"#,
    );
    contains(
        &line_inside(&crs),
        r#"DATUM["unknown using nadgrids=@null","#,
    );
    assert_eq!(proj5(&crs).replace(" +wktext", ""), input);
}

// Upstream: test_io.cpp io.projparse_merc_stere_polar_variant_B
#[test]
fn merc_stere_polar_variant_b() {
    let crs = read("+proj=stere +lat_0=90 +lat_ts=70 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Polar Stereographic (variant B)",ID["EPSG",9829]]"#,
    );
}

// Upstream: test_io.cpp io.projparse_merc_stere_polar_variant_A
#[test]
fn merc_stere_polar_variant_a() {
    let crs = read("+proj=stere +lat_0=-90 +k=0.994 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Polar Stereographic (variant A)",ID["EPSG",9810]]"#,
    );
}

// Upstream: test_io.cpp io.projparse_merc_stere_polar_k_and_lat_ts
#[test]
fn merc_stere_polar_k_and_lat_ts() {
    let crs = read("+proj=stere +lat_0=90 +lat_ts=90 +k=1 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"METHOD["Polar Stereographic (variant B)",ID["EPSG",9829]]"#,
    );
    contains(
        &line_inside(&crs),
        r#"PARAMETER["Latitude of standard parallel",90"#,
    );
    assert_eq!(
        proj4(&crs),
        "+proj=stere +lat_0=90 +lat_ts=90 +lon_0=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_merc_stere_polar_k_and_lat_ts_incompatible
#[test]
fn merc_stere_polar_k_and_lat_ts_incompatible() {
    refuse("+proj=stere +lat_0=90 +lat_ts=70 +k=0.994 +type=crs");
}

// Upstream: test_io.cpp io.projparse_merc_stere
#[test]
fn merc_stere() {
    let crs = read("+proj=stere +lat_0=30 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), r#"METHOD["Stereographic"]"#);
}

// Upstream: test_io.cpp io.projparse_utm
#[test]
fn utm() {
    let crs = read("+proj=utm +zone=1 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"CONVERSION["UTM zone 1N",METHOD["Transverse Mercator",ID["EPSG",9807]]"#,
    );
    contains(&line_inside(&crs), r#""Longitude of natural origin",-177,"#);
    contains(&line_inside(&crs), r#""False northing",0,"#);
}

// Upstream: test_io.cpp io.projparse_utm_south
#[test]
fn utm_south() {
    let crs = read("+proj=utm +zone=1 +south +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"CONVERSION["UTM zone 1S",METHOD["Transverse Mercator",ID["EPSG",9807]]"#,
    );
    contains(&line_inside(&crs), r#""Longitude of natural origin",-177,"#);
    contains(&line_inside(&crs), r#""False northing",10000000,"#);
}

// Upstream: test_io.cpp io.projparse_laea_north_pole
#[test]
fn laea_north_pole() {
    let crs = read("+proj=laea +lat_0=90 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), r#"AXIS["(E)",south"#);
    contains(&line_inside(&crs), r#"AXIS["(N)",south"#);
}

// Upstream: test_io.cpp io.projparse_laea_south_pole
#[test]
fn laea_south_pole() {
    let crs = read("+proj=laea +lat_0=-90 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(&line_inside(&crs), r#"AXIS["(E)",north"#);
    contains(&line_inside(&crs), r#"AXIS["(N)",north"#);
}

// Upstream: test_io.cpp io.projparse_laea_spherical
#[test]
fn laea_spherical() {
    let crs = read("+proj=laea +R=6371228 +type=crs");
    assert_eq!(method(&crs).epsg_code(), Some(1027));
    let Crs::Projected(projected) = &crs else {
        panic!("not a projected CRS");
    };
    // The method for an ellipsoid means the same on a sphere.
    let values = method_values(2);
    let conversion = Conversion::from_method_code(ObjectProperties::default(), 9820, values);
    let other: Crs = ProjectedCrs::new(
        ObjectProperties::default(),
        Arc::clone(projected.base()),
        conversion.unwrap(),
        projected.coordinate_system().clone(),
    )
    .unwrap()
    .into();
    assert_eq!(method(&other).epsg_code(), Some(9820));
    assert!(crs.is_equivalent_to(&other, Criterion::Equivalent, None));
    assert!(other.is_equivalent_to(&crs, Criterion::Equivalent, None));
}

// Upstream: test_io.cpp io.projparse_laea_ellipsoidal
#[test]
fn laea_ellipsoidal() {
    let crs = read("+proj=laea +ellps=WGS84 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(9820));
}

// Upstream: test_io.cpp io.projparse_laea_spherical_on_ellipsoid
#[test]
fn laea_spherical_on_ellipsoid() {
    let input =
        "+proj=laea +R_A +lat_0=0 +lon_0=0 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(1027));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_eqc_spherical
#[test]
fn eqc_spherical() {
    let crs = read("+proj=eqc +R=6371228 +type=crs");
    assert_eq!(method(&crs).epsg_code(), Some(1029));
    let Crs::Projected(projected) = &crs else {
        panic!("not a projected CRS");
    };
    // The method for an ellipsoid means the same on a sphere.
    let values = method_values(3);
    let conversion = Conversion::from_method_code(ObjectProperties::default(), 1028, values);
    let other: Crs = ProjectedCrs::new(
        ObjectProperties::default(),
        Arc::clone(projected.base()),
        conversion.unwrap(),
        projected.coordinate_system().clone(),
    )
    .unwrap()
    .into();
    assert_eq!(method(&other).epsg_code(), Some(1028));
    assert!(crs.is_equivalent_to(&other, Criterion::Equivalent, None));
    assert!(other.is_equivalent_to(&crs, Criterion::Equivalent, None));
}

// Upstream: test_io.cpp io.projparse_eqc_ellipsoidal
#[test]
fn eqc_ellipsoidal() {
    let crs = read("+proj=eqc +ellps=WGS84 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(1028));
}

// Upstream: test_io.cpp io.projparse_non_earth_ellipsoid
#[test]
fn non_earth_ellipsoid() {
    let input = "+proj=merc +lon_0=0 +k=1 +x_0=0 +y_0=0 +R=1 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_ortho_ellipsoidal
#[test]
fn ortho_ellipsoidal() {
    let input =
        "+proj=ortho +lat_0=0 +lon_0=0 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(9840));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_ortho_with_alpha
#[test]
fn ortho_with_alpha() {
    let input = "+proj=ortho +lat_0=0 +lon_0=0 +alpha=12 +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(1130));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_ortho_with_scale
#[test]
fn ortho_with_scale() {
    let input = "+proj=ortho +lat_0=0 +lon_0=0 +alpha=0 +k=0.9 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).epsg_code(), Some(1130));
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_ortho_spherical_on_ellipsoid
#[test]
fn ortho_spherical_on_ellipsoid() {
    let input =
        "+proj=ortho +f=0 +lat_0=0 +lon_0=0 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).properties().name(), "Orthographic (Spherical)");
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_ortho_spherical_on_sphere
#[test]
fn ortho_spherical_on_sphere() {
    let input =
        "+proj=ortho +lat_0=0 +lon_0=0 +x_0=0 +y_0=0 +R=6378137 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_peirce_q_square
#[test]
fn peirce_q_square() {
    let crs = read("+proj=peirce_q +shape=square +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=peirce_q +shape=square +lat_0=90 +lon_0=0 +k_0=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_peirce_q_diamond
#[test]
fn peirce_q_diamond() {
    let crs = read("+proj=peirce_q +shape=diamond +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=peirce_q +shape=diamond +lat_0=90 +lon_0=0 +k_0=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_peirce_q_horizontal
#[test]
fn peirce_q_horizontal() {
    let input = "+proj=peirce_q +shape=horizontal +datum=WGS84 +units=m +no_defs +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(proj4(&crs), input);
}

// Upstream: test_io.cpp io.projparse_peirce_q_invalid_lat_0
#[test]
fn peirce_q_invalid_lat_0() {
    let crs = read("+proj=peirce_q +lat_0=0 +shape=square +type=crs");
    is_kind(&crs, CrsKind::Projected);
    refuse_proj4(&crs);
}

// Upstream: test_io.cpp io.projparse_peirce_q_invalid_k_0
#[test]
fn peirce_q_invalid_k_0() {
    let crs = read("+proj=peirce_q +k_0=0.5 +shape=square +type=crs");
    is_kind(&crs, CrsKind::Projected);
    refuse_proj4(&crs);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_axisswap_unitconvert_longlat_proj
#[test]
fn axisswap_unitconvert_longlat_proj() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=lcc +lat_1=49.5 +lat_0=49.5 +lon_0=0 +k_0=0.999877341 +x_0=600000 +y_0=200000 +ellps=clrk80ign +pm=paris",
    );
    is_kind(&crs, CrsKind::Projected);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_axisswap_unitconvert_proj_axisswap
#[test]
fn axisswap_unitconvert_proj_axisswap() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=axisswap +order=2,1",
    );
    is_kind(&crs, CrsKind::Projected);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_axisswap_unitconvert_proj_unitconvert
#[test]
fn axisswap_unitconvert_proj_unitconvert() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=unitconvert +xy_in=m +xy_out=ft",
    );
    is_kind(&crs, CrsKind::Projected);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_axisswap_unitconvert_proj_unitconvert_numeric_axisswap
#[test]
fn axisswap_unitconvert_proj_unitconvert_numeric_axisswap() {
    let crs = read(
        "+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=unitconvert +xy_in=m +xy_out=2.5 +step +proj=axisswap +order=-2,-1",
    );
    is_kind(&crs, CrsKind::Projected);
}

// Upstream: test_io.cpp io.projparse_projected_units
#[test]
fn projected_units() {
    let crs = read("+proj=tmerc +x_0=0.304800609601219 +units=us-ft +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"PARAMETER["False easting",1,LENGTHUNIT["US survey foot",0.304800609601219]"#,
    );
    contains(
        &line_inside(&crs),
        r#"AXIS["(E)",east,ORDER[1],LENGTHUNIT["US survey foot",0.304800609601219]"#,
    );
}

// Upstream: test_io.cpp io.projparse_projected_to_meter_known
#[test]
fn projected_to_meter_known() {
    let crs = read("+proj=tmerc +to_meter=0.304800609601219 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"PARAMETER["False easting",0,LENGTHUNIT["US survey foot",0.304800609601219]"#,
    );
    contains(
        &line_inside(&crs),
        r#"AXIS["(E)",east,ORDER[1],LENGTHUNIT["US survey foot",0.304800609601219]"#,
    );
}

// Upstream: test_io.cpp io.projparse_projected_to_meter_unknown
#[test]
fn projected_to_meter_unknown() {
    let crs = read("+proj=tmerc +to_meter=0.1234 +type=crs");
    is_kind(&crs, CrsKind::Projected);
    contains(
        &line_inside(&crs),
        r#"PARAMETER["False easting",0,LENGTHUNIT["unknown",0.1234]"#,
    );
    contains(
        &line_inside(&crs),
        r#"AXIS["(E)",east,ORDER[1],LENGTHUNIT["unknown",0.1234]"#,
    );
}

// Upstream: test_io.cpp io.projparse_projected_vunits
#[test]
fn projected_vunits() {
    let crs = read("+proj=tmerc +vunits=ft +type=crs");
    let axes = crs.coordinate_system().unwrap().axes();
    assert_eq!(axes.len(), 3);
    assert_eq!(axes[2].unit().name(), "foot");
}

// Upstream: test_io.cpp io.projparse_projected_unknown
#[test]
fn projected_unknown() {
    let conversion = r#"CONVERSION["unknown",METHOD["PROJ mbt_s"],PARAMETER["lat_0",45,ANGLEUNIT["degree",0.0174532925199433]],PARAMETER["lon_0",0,ANGLEUNIT["degree",0.0174532925199433]],PARAMETER["k",1,SCALEUNIT["unity",1]],PARAMETER["x_0",10,LENGTHUNIT["metre",1]],PARAMETER["y_0",0,LENGTHUNIT["metre",1]]]"#;
    let wkt1 = r#"PROJCS["unknown",GEOGCS["unknown",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563,AUTHORITY["EPSG","7030"]],AUTHORITY["EPSG","6326"]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["degree",0.0174532925199433,AUTHORITY["EPSG","9122"]]],PROJECTION["custom_proj4"],UNIT["metre",1,AUTHORITY["EPSG","9001"]],AXIS["Easting",EAST],AXIS["Northing",NORTH],EXTENSION["PROJ4","+proj=mbt_s +lat_0=45 +lon_0=0 +k=1 +x_0=10 +y_0=0 +datum=WGS84"]]"#;
    let crs = read(
        "+proj=mbt_s +unused_flag +lat_0=45 +lon_0=0 +k=1 +x_0=10 +y_0=0 +datum=WGS84 +type=crs",
    );
    contains(&line_inside(&crs), conversion);
    let options = WktOptions::new(WktVersion::Wkt1Gdal).with_multi_line(false);
    assert_eq!(write(&crs, &options), wkt1);
    contains(&line_inside(&read_wkt(wkt1)), conversion);
    assert_eq!(
        proj5(&crs),
        "+proj=mbt_s +lat_0=45 +lon_0=0 +k=1 +x_0=10 +y_0=0 +datum=WGS84 +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_geocent
#[test]
fn geocent() {
    let crs = read("+proj=geocent +ellps=WGS84 +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        line_inside(&crs),
        r#"GEODCRS["unknown",DATUM["Unknown based on WGS 84 ellipsoid",ELLIPSOID["WGS 84",6378137,298.257223563,LENGTHUNIT["metre",1]]],PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433]],CS[Cartesian,3],AXIS["(X)",geocentricX,ORDER[1],LENGTHUNIT["metre",1]],AXIS["(Y)",geocentricY,ORDER[2],LENGTHUNIT["metre",1]],AXIS["(Z)",geocentricZ,ORDER[3],LENGTHUNIT["metre",1]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_geocent_towgs84
#[test]
fn geocent_towgs84() {
    let crs = read("+proj=geocent +ellps=WGS84 +towgs84=1,2,3 +type=crs");
    is_kind(&crs, CrsKind::Bound);
    contains(
        &line_inside(&crs),
        r#"METHOD["Geocentric translations (geocentric domain)"#,
    );
    contains(&line_inside(&crs), r#"PARAMETER["X-axis translation",1"#);
    contains(&line_inside(&crs), r#"PARAMETER["Y-axis translation",2"#);
    contains(&line_inside(&crs), r#"PARAMETER["Z-axis translation",3"#);
    assert_eq!(
        proj4(&crs),
        "+proj=geocent +ellps=WGS84 +towgs84=1,2,3,0,0,0,0 +units=m +no_defs +type=crs"
    );
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_cart_unit
#[test]
fn cart_unit() {
    let crs = read(
        "+proj=pipeline +step +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=km +z_out=km",
    );
    is_kind(&crs, CrsKind::Geodetic);
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_cart_unit_numeric
#[test]
fn cart_unit_numeric() {
    let crs = read(
        "+proj=pipeline +step +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=500 +z_out=500",
    );
    is_kind(&crs, CrsKind::Geodetic);
}

// Upstream: test_io.cpp io.projparse_longlat_wktext
#[test]
fn longlat_wktext() {
    let crs = read("+proj=longlat +foo +wktext +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(proj4(&crs), "+proj=longlat +datum=WGS84 +no_defs +type=crs");
}

// Upstream: test_io.cpp io.projparse_geocent_wktext
#[test]
fn geocent_wktext() {
    let crs = read("+proj=geocent +foo +wktext +type=crs");
    is_kind(&crs, CrsKind::Geodetic);
    assert_eq!(
        proj4(&crs),
        "+proj=geocent +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_geoc
#[test]
fn geoc() {
    let crs = read("+proj=longlat +geoc +datum=WGS84 +no_defs +type=crs");
    assert!(crs.geodetic_crs().unwrap().is_spherical_planetocentric());
    refuse_proj4(&crs);
}

// Upstream: test_io.cpp io.projparse_topocentric
#[test]
fn topocentric() {
    let crs = read(
        "+proj=topocentric +datum=WGS84 +X_0=-3982059.42 +Y_0=3331314.88 +Z_0=3692463.58 +no_defs +type=crs",
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        wkt_2019(&crs),
        r#"PROJCRS["unknown",
    BASEGEODCRS["unknown",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]],
            ID["EPSG",6326]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8901]]],
    CONVERSION["unknown",
        METHOD["Geocentric/topocentric conversions",
            ID["EPSG",9836]],
        PARAMETER["Geocentric X of topocentric origin",-3982059.42,
            LENGTHUNIT["metre",1],
            ID["EPSG",8837]],
        PARAMETER["Geocentric Y of topocentric origin",3331314.88,
            LENGTHUNIT["metre",1],
            ID["EPSG",8838]],
        PARAMETER["Geocentric Z of topocentric origin",3692463.58,
            LENGTHUNIT["metre",1],
            ID["EPSG",8839]]],
    CS[Cartesian,3],
        AXIS["topocentric East (U)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["topocentric North (V)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["topocentric Up (W)",up,
            ORDER[3],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#
    );
}

// Upstream: test_io.cpp io.projparse_projected_wktext
#[test]
fn projected_wktext() {
    let crs = read("+proj=merc +foo +wktext +type=crs");
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=merc +lon_0=0 +k=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// The operation from EPSG:4326 is checked in projrs-db/tests/proj_string_operations.rs.
// Upstream: test_io.cpp io.projparse_ob_tran_longlat
#[test]
fn ob_tran_longlat() {
    for name in ["longlat", "lonlat", "latlong", "latlon"] {
        let crs = read(&format!(
            "+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 \
         +step +proj=unitconvert +xy_in=deg +xy_out=rad \
         +step +proj=ob_tran +o_proj={name} +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 +ellps=WGS84 \
         +step +proj=axisswap +order=2,1"
        ));
        let crs = crs.geodetic_crs().unwrap();
        assert!(crs.base().is_some() && crs.is_geographic());
        let degrees = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
        assert_eq!(*crs.coordinate_system(), degrees);
    }
}

// Upstream: test_io.cpp io.projparse_ob_tran_rhealpix
#[test]
fn ob_tran_rhealpix() {
    let input = "+proj=ob_tran +o_proj=rhealpix +o_lat_p=90 +o_lon_p=-180 +lon_0=180 +north_square=1 +south_square=0 +ellps=WGS84 +type=crs";
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(proj5(&crs), input);
}

// Upstream: test_io.cpp io.projparse_longlat_title
#[test]
fn longlat_title() {
    let crs = read(
        "+title=Ile d'Amsterdam 1963 +proj=longlat +towgs84=109.7530,-528.1330,-362.2440 \
     +a=6378388.0000 +rf=297.0000000000000 +units=m +no_defs +type=crs",
    );
    let Crs::Bound(bound) = &crs else {
        panic!("not a bound CRS");
    };
    is_kind(bound.base(), CrsKind::Geodetic);
    assert_eq!(bound.base().properties().name(), "Ile d'Amsterdam 1963");
    assert_eq!(datum(&crs).properties().name(), "Ile d'Amsterdam 1963");
    assert_eq!(
        bound.transformation().towgs84_parameters(),
        Some([109.753, -528.133, -362.244, 0.0, 0.0, 0.0, 0.0])
    );
    assert_eq!(
        proj4(&crs),
        "+proj=longlat +ellps=intl +towgs84=109.753,-528.133,-362.244,0,0,0,0 +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_projected_title
#[test]
fn projected_title() {
    let crs = read(
        "+title=Amsterdam 1963 +proj=tmerc +towgs84=109.7530,-528.1330,-362.2440 \
     +a=6378388.0000 +rf=297.0000000000000 +lat_0=0.000000000 +lon_0=75.000000000 \
     +k_0=0.99960000 +x_0=500000.000 +y_0=10000000.000 +units=m +no_defs +type=crs",
    );
    let Crs::Bound(bound) = &crs else {
        panic!("not a bound CRS");
    };
    let Crs::Projected(projected) = &**bound.base() else {
        panic!("not a projected CRS");
    };
    assert_eq!(projected.properties().name(), "Amsterdam 1963");
    assert_eq!(projected.base().properties().name(), "unknown");
    assert_eq!(
        proj4(&crs),
        "+proj=utm +zone=43 +south +ellps=intl +towgs84=109.753,-528.133,-362.244,0,0,0,0 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp io.projparse_errors
#[test]
fn errors() {
    refuse("");
    refuse("foo");
    refuse("inv");
    refuse("step");
    refuse("proj=unknown +type=crs");
    refuse("proj=pipeline step proj=unitconvert step proj=longlat a=invalid");
    refuse("proj=pipeline step proj=pipeline");
    refuse("proj=pipeline step init=epsg:4326 init=epsg:4326");
    refuse("proj=\tinit= +type=crs");
}

// Upstream: test_io.cpp io.projparse_longlat_errors
#[test]
fn longlat_errors() {
    refuse("+proj=longlat +datum=unknown +type=crs");
    refuse("+proj=longlat +ellps=unknown +type=crs");
    refuse("+proj=longlat +a=invalid +b=1 +type=crs");
    refuse("+proj=longlat +a=1 +b=invalid +type=crs");
    refuse("+proj=longlat +a=invalid +rf=1 +type=crs");
    refuse("+proj=longlat +a=1 +rf=invalid +type=crs");
    refuse("+proj=longlat +a=1 +f=invalid +type=crs");
    refuse("+proj=longlat +R=invalid +type=crs");
    refuse("+proj=longlat +b=1 +type=crs");
    refuse("+proj=longlat +rf=1 +type=crs");
    refuse("+proj=longlat +f=0 +type=crs");
    refuse("+proj=longlat +pm=unknown +type=crs");
    refuse("+proj=longlat +ellps=GRS80 +towgs84=1.2,2,3,4,5,6,invalid +type=crs");
    refuse("+proj=longlat +axis=foo +type=crs");
    refuse(
        "+proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=foo",
    );
    refuse("+proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=axisswap");
    refuse("+proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=axisswap +order=0,0");
    // Only an error or an answer matters here, not an endless loop.
    let _ = ProjStringReader::new().read("+=x;proj=pipeline step proj=push +type=crs");
}

// Upstream: test_io.cpp io.projparse_projected_errors
#[test]
fn projected_errors() {
    refuse("+proj=tmerc +units=foo +type=crs");
    refuse("+proj=tmerc +x_0=foo +type=crs");
    refuse("+proj=tmerc +lat_0=foo +type=crs");
    refuse(
        "+type=crs +proj=pipeline +step +proj=longlat +ellps=WGS84 +step +proj=tmerc +ellps=WGS84 +lat_0=0 +pm=paris",
    );
}
