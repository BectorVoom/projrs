//! Writing WKT. The texts come from upstream's unit tests.

#![allow(clippy::unwrap_used)]

mod crs_samples;

use crs_samples::*;
use projrs_core::conversion::{Conversion, OperationMethod, Transformation};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{
    BoundCrs, Crs, EngineeringCrs, GeodeticCrs, ProjectedCrs, TemporalCrs, VerticalCrs,
};
use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, EngineeringDatum, GeodeticDatum, ParametricDatum,
    PrimeMeridian, TemporalDatum, VerticalDatum,
};
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{DateTime, ObjectProperties};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};
use projrs_core::wkt::WktVersion::{
    self, Wkt1Esri, Wkt1Gdal, Wkt2_2015, Wkt2_2015Simplified, Wkt2_2019, Wkt2_2019Simplified,
};
use projrs_core::wkt::{WktAxisRule, WktExport, WktOptions};

const fn version(version: WktVersion) -> WktOptions {
    WktOptions::new(version)
}

const fn wkt2_2015() -> WktOptions {
    version(Wkt2_2015)
}

const fn wkt2_2019() -> WktOptions {
    version(Wkt2_2019)
}

const fn gdal() -> WktOptions {
    version(Wkt1Gdal)
}

const fn esri() -> WktOptions {
    version(Wkt1Esri)
}

#[track_caller]
fn check(object: &impl WktExport, options: &WktOptions, expected: &str) {
    let expected = expected.trim_start_matches('\n');
    assert_text(&object.to_wkt(options).unwrap(), expected);
}

#[track_caller]
fn assert_text(actual: &str, expected: &str) {
    assert!(
        actual == expected,
        "wrote\n{actual}\ninstead of\n{expected}"
    );
}

fn year(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::YEAR)
}

fn geocentric() -> GeodeticCrs {
    GeodeticCrs::new(
        epsg("WGS 84", 4328),
        GeodeticDatum::epsg_6326(),
        CoordinateSystem::geocentric(METRE),
    )
    .unwrap()
}

fn system_with_meridians() -> CoordinateSystem {
    system(
        CoordinateSystemKind::Cartesian,
        vec![
            axis("Easting", "X", AxisDirection::South).with_meridian(degrees(90.0)),
            axis("Northing", "Y", AxisDirection::South).with_meridian(degrees(180.0)),
        ],
    )
}

fn crs_with_two_ids() -> GeodeticCrs {
    let properties = named("WGS 84")
        .with_id(Identifier::new("authorityA", "codeA"))
        .with_id(Identifier::new("authorityB", "codeB"));
    let datum = GeodeticDatum::epsg_6326();
    GeodeticCrs::new(properties, datum, CoordinateSystem::geocentric(METRE)).unwrap()
}

fn vertical_datum() -> VerticalDatum {
    VerticalDatum::new(epsg("Ordnance Datum Newlyn", 5101)).with_anchor("my anchor")
}

fn bound() -> BoundCrs {
    let base = GeodeticCrs::new(
        named("my GEOGCRS"),
        GeodeticDatum::epsg_6326(),
        CoordinateSystem::latitude_longitude(DEGREE),
    )
    .unwrap();
    let system = CoordinateSystem::easting_northing(METRE);
    let crs = ProjectedCrs::new(named("my PROJCRS"), base, utm(31), system).unwrap();
    BoundCrs::from_towgs84(shared(crs), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]).unwrap()
}

fn bound_to_another_hub() -> BoundCrs {
    let (base, hub) = (GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4807());
    let shift = BoundCrs::from_towgs84(shared(base.clone()), &[1.0, 2.0, 3.0]).unwrap();
    let transformation = shift.transformation().clone();
    BoundCrs::new(named(""), shared(base), shared(hub), transformation)
}

fn bound_without_method() -> BoundCrs {
    let (base, hub) = (
        shared(GeodeticCrs::epsg_4807()),
        shared(GeodeticCrs::epsg_4326()),
    );
    let method = OperationMethod::new(named(""));
    let transformation =
        Transformation::new(named(""), base.clone(), hub.clone(), method, Vec::new());
    BoundCrs::new(named(""), base, hub, transformation)
}

fn time_crs(
    name: &str,
    datum: (&str, &str),
    kind: CoordinateSystemKind,
    time: Axis,
) -> TemporalCrs {
    let calendar = TemporalDatum::PROLEPTIC_GREGORIAN;
    let datum = TemporalDatum::new(named(datum.0), DateTime::new(datum.1), calendar);
    TemporalCrs::new(named(name), datum, system(kind, vec![time])).unwrap()
}

fn time_axis(name: &str, abbreviation: &str, unit: &str, factor: f64) -> Axis {
    let unit = UnitOfMeasure::new(unit, factor, UnitKind::Time);
    Axis::new(named(name), abbreviation, AxisDirection::Future, unit)
}

fn milliseconds() -> TemporalCrs {
    time_crs(
        "GPS milliseconds",
        ("GPS time origin", "1980-01-01T00:00:00.0Z"),
        CoordinateSystemKind::TemporalCount,
        time_axis("", "T", "milliseconds (ms)", 0.001),
    )
}

fn hours() -> TemporalCrs {
    time_crs(
        "Calendar hours from 1979-12-29",
        ("29 December 1979", "1979-12-29T00"),
        CoordinateSystemKind::TemporalCount,
        time_axis("Time", "", "hour", 0.0),
    )
}

fn years() -> TemporalCrs {
    time_crs(
        "Decimal Years CE",
        ("Common Era", "0000"),
        CoordinateSystemKind::TemporalMeasure,
        time_axis("Decimal years", "a", "year", 0.0),
    )
}

fn derived_engineering_crs() -> EngineeringCrs {
    derived_engineering(CoordinateSystem::easting_northing(METRE))
}

fn vertical_in_feet() -> VerticalCrs {
    let method = OperationMethod::new(epsg("Change of Vertical Unit", 1104));
    let name = named("Vertical Axis Unit Conversion");
    VerticalCrs::derived(
        named("Derived vertCRS"),
        vertical(),
        Conversion::new(name, method, Vec::new()),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::FOOT),
    )
    .unwrap()
}

fn ensemble(name: &str, members: Vec<Datum>) -> DatumEnsemble {
    DatumEnsemble::new(named(name), members, PositionalAccuracy::new("100")).unwrap()
}

fn geographic_ensemble(properties: ObjectProperties) -> GeodeticCrs {
    let datum = Datum::Geodetic(GeodeticDatum::epsg_6326());
    let datum = ensemble("", vec![datum.clone(), datum]);
    let system = CoordinateSystem::latitude_longitude(DEGREE);
    GeodeticCrs::new(properties, datum, system).unwrap()
}

fn geodetic_ensemble() -> DatumEnsemble {
    let members = vec![
        Datum::Geodetic(GeodeticDatum::epsg_6326()),
        Datum::Geodetic(geodetic_datum("other datum")),
    ];
    ensemble("test", members)
}

fn vertical_ensemble() -> DatumEnsemble {
    let datum = |name| Datum::Vertical(VerticalDatum::new(named(name)));
    ensemble("", vec![datum("vdatum1"), datum("vdatum2")])
}

fn geodetic_datum(name: &str) -> GeodeticDatum {
    let ellipsoid = EllipsoidDefinition::wgs84();
    GeodeticDatum::new(named(name), ellipsoid, PrimeMeridian::greenwich())
}

fn moving_geodetic_datum() -> GeodeticDatum {
    geodetic_datum("test")
        .with_anchor("My anchor")
        .with_frame_reference_epoch(year(2018.5), Some("My model".to_owned()))
}

fn moving_vertical_datum() -> VerticalDatum {
    VerticalDatum::new(named("test"))
        .with_anchor("My anchor")
        .with_frame_reference_epoch(year(2018.5), Some("My model".to_owned()))
}

fn calendar(origin: &str) -> TemporalDatum {
    let calendar = TemporalDatum::PROLEPTIC_GREGORIAN;
    TemporalDatum::new(named("Gregorian calendar"), DateTime::new(origin), calendar)
}

// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT2
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT2_2019
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT2_SIMPLIFIED
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT2_SIMPLIFIED_single_line
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT2_2019_SIMPLIFIED
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT1_GDAL
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT1_GDAL_with_axis
// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT1_ESRI_without_database
#[test]
fn known_geographic_crs_are_written() {
    check(
        &GeodeticCrs::epsg_4326(),
        &wkt2_2015(),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]],
    ID["EPSG",4326]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &wkt2_2019(),
        r#"
GEOGCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]],
    ID["EPSG",4326]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &version(Wkt2_2015Simplified),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[ellipsoidal,2],
        AXIS["latitude",north],
        AXIS["longitude",east],
        UNIT["degree",0.0174532925199433],
    ID["EPSG",4326]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &version(Wkt2_2015Simplified).with_multi_line(false),
        r#"GEODCRS["WGS 84",DATUM["World Geodetic System 1984",ELLIPSOID["WGS 84",6378137,298.257223563]],CS[ellipsoidal,2],AXIS["latitude",north],AXIS["longitude",east],UNIT["degree",0.0174532925199433],ID["EPSG",4326]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &version(Wkt2_2019Simplified),
        r#"
GEOGCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[ellipsoidal,2],
        AXIS["latitude",north],
        AXIS["longitude",east],
        UNIT["degree",0.0174532925199433],
    ID["EPSG",4326]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &gdal(),
        r#"
GEOGCS["WGS 84",
    DATUM["WGS_1984",
        SPHEROID["WGS 84",6378137,298.257223563,
            AUTHORITY["EPSG","7030"]],
        AUTHORITY["EPSG","6326"]],
    PRIMEM["Greenwich",0,
        AUTHORITY["EPSG","8901"]],
    UNIT["degree",0.0174532925199433,
        AUTHORITY["EPSG","9122"]],
    AUTHORITY["EPSG","4326"]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &gdal().with_axis_rule(WktAxisRule::Always),
        r#"
GEOGCS["WGS 84",
    DATUM["WGS_1984",
        SPHEROID["WGS 84",6378137,298.257223563,
            AUTHORITY["EPSG","7030"]],
        AUTHORITY["EPSG","6326"]],
    PRIMEM["Greenwich",0,
        AUTHORITY["EPSG","8901"]],
    UNIT["degree",0.0174532925199433,
        AUTHORITY["EPSG","9122"]],
    AXIS["Latitude",NORTH],
    AXIS["Longitude",EAST],
    AUTHORITY["EPSG","4326"]]"#,
    );
    check(
        &GeodeticCrs::epsg_4326(),
        &esri(),
        r#"GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]]"#,
    );
}

// Upstream: test_crs.cpp crs.EPSG_4979_as_WKT2_SIMPLIFIED
// Upstream: test_crs.cpp crs.EPSG_4979_as_WKT2_2019_SIMPLIFIED
// Upstream: test_crs.cpp crs.EPSG_4979_as_WKT1_GDAL
// Upstream: test_crs.cpp crs.EPSG_4979_as_WKT1_GDAL_with_axis_not_strict_mode
// Upstream: test_crs.cpp crs.EPSG_4979_as_WKT1_ESRI
#[test]
fn geographic_crs_with_height_are_written() {
    check(
        &GeodeticCrs::epsg_4979(),
        &version(Wkt2_2015Simplified),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[ellipsoidal,3],
        AXIS["latitude",north,
            UNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            UNIT["degree",0.0174532925199433]],
        AXIS["ellipsoidal height",up,
            UNIT["metre",1]],
    ID["EPSG",4979]]"#,
    );
    check(
        &GeodeticCrs::epsg_4979(),
        &version(Wkt2_2019Simplified),
        r#"
GEOGCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[ellipsoidal,3],
        AXIS["latitude",north,
            UNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            UNIT["degree",0.0174532925199433]],
        AXIS["ellipsoidal height",up,
            UNIT["metre",1]],
    ID["EPSG",4979]]"#,
    );
    assert!(GeodeticCrs::epsg_4979().to_wkt(&gdal()).is_err());
    check(
        &GeodeticCrs::epsg_4979(),
        &gdal()
            .with_strict(false)
            .with_axis_rule(WktAxisRule::Always),
        r#"
GEOGCS["WGS 84",
    DATUM["WGS_1984",
        SPHEROID["WGS 84",6378137,298.257223563,
            AUTHORITY["EPSG","7030"]],
        AUTHORITY["EPSG","6326"]],
    PRIMEM["Greenwich",0,
        AUTHORITY["EPSG","8901"]],
    UNIT["degree",0.0174532925199433,
        AUTHORITY["EPSG","9122"]],
    AXIS["Latitude",NORTH],
    AXIS["Longitude",EAST],
    AXIS["Ellipsoidal height",UP],
    AUTHORITY["EPSG","4979"]]"#,
    );
    check(
        &GeodeticCrs::epsg_4979(),
        &esri(),
        r#"GEOGCS["WGS_1984_3D",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433],LINUNIT["Meter",1.0]]"#,
    );
}

// Upstream: test_crs.cpp crs.EPSG_4807_as_WKT2
// Upstream: test_crs.cpp crs.EPSG_4807_as_WKT2_SIMPLIFIED
// Upstream: test_crs.cpp crs.EPSG_4807_as_WKT1_GDAL
// Upstream: test_crs.cpp crs.EPSG_4807_as_WKT1_ESRI_without_database
#[test]
fn prime_meridians_and_other_datums_are_written() {
    check(
        &GeodeticCrs::epsg_4807(),
        &wkt2_2015(),
        r#"
GEODCRS["NTF (Paris)",
    DATUM["Nouvelle Triangulation Francaise (Paris)",
        ELLIPSOID["Clarke 1880 (IGN)",6378249.2,293.466021293627,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Paris",2.5969213,
        ANGLEUNIT["grad",0.015707963267949]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["grad",0.015707963267949]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["grad",0.015707963267949]],
    ID["EPSG",4807]]"#,
    );
    check(
        &GeodeticCrs::epsg_4807(),
        &version(Wkt2_2015Simplified),
        r#"
GEODCRS["NTF (Paris)",
    DATUM["Nouvelle Triangulation Francaise (Paris)",
        ELLIPSOID["Clarke 1880 (IGN)",6378249.2,293.466021293627]],
    PRIMEM["Paris",2.5969213],
    CS[ellipsoidal,2],
        AXIS["latitude",north],
        AXIS["longitude",east],
        UNIT["grad",0.015707963267949],
    ID["EPSG",4807]]"#,
    );
    check(
        &GeodeticCrs::epsg_4807(),
        &gdal(),
        r#"
GEOGCS["NTF (Paris)",
    DATUM["Nouvelle_Triangulation_Francaise_Paris",
        SPHEROID["Clarke 1880 (IGN)",6378249.2,293.466021293627,
            AUTHORITY["EPSG","7011"]],
        AUTHORITY["EPSG","6807"]],
    PRIMEM["Paris",2.33722917,
        AUTHORITY["EPSG","8903"]],
    UNIT["grad",0.015707963267949,
        AUTHORITY["EPSG","9105"]],
    AUTHORITY["EPSG","4807"]]"#,
    );
    check(
        &GeodeticCrs::epsg_4807(),
        &esri(),
        r#"GEOGCS["GCS_NTF_Paris",DATUM["D_Nouvelle_Triangulation_Francaise_Paris",SPHEROID["Clarke_1880_IGN",6378249.2,293.466021293627]],PRIMEM["Paris",2.33722917],UNIT["Grad",0.015707963267949]]"#,
    );
    check(
        &GeodeticCrs::epsg_4267(),
        &wkt2_2015(),
        r#"
GEODCRS["NAD27",
    DATUM["North American Datum 1927",
        ELLIPSOID["Clarke 1866",6378206.4,294.978698213898,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]],
    ID["EPSG",4267]]"#,
    );
    check(
        &GeodeticCrs::epsg_4269(),
        &wkt2_2015(),
        r#"
GEODCRS["NAD83",
    DATUM["North American Datum 1983",
        ELLIPSOID["GRS 1980",6378137,298.257222101,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]],
    ID["EPSG",4269]]"#,
    );
}

// Upstream: test_crs.cpp crs.geocentricCRS_as_WKT2
// Upstream: test_crs.cpp crs.geocentricCRS_as_WKT2_simplified
// Upstream: test_crs.cpp crs.geocentricCRS_as_WKT1_GDAL
#[test]
fn geocentric_crs_are_written() {
    check(
        &geocentric(),
        &wkt2_2015(),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[Cartesian,3],
        AXIS["(X)",geocentricX,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["(Y)",geocentricY,
            ORDER[2],
            LENGTHUNIT["metre",1]],
        AXIS["(Z)",geocentricZ,
            ORDER[3],
            LENGTHUNIT["metre",1]],
    ID["EPSG",4328]]"#,
    );
    check(
        &geocentric(),
        &wkt2_2019(),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[Cartesian,3],
        AXIS["(X)",geocentricX,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["(Y)",geocentricY,
            ORDER[2],
            LENGTHUNIT["metre",1]],
        AXIS["(Z)",geocentricZ,
            ORDER[3],
            LENGTHUNIT["metre",1]],
    ID["EPSG",4328]]"#,
    );
    check(
        &geocentric(),
        &version(Wkt2_2015Simplified),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[Cartesian,3],
        AXIS["(X)",geocentricX],
        AXIS["(Y)",geocentricY],
        AXIS["(Z)",geocentricZ],
        UNIT["metre",1],
    ID["EPSG",4328]]"#,
    );
    check(
        &geocentric(),
        &gdal(),
        r#"
GEOCCS["WGS 84",
    DATUM["WGS_1984",
        SPHEROID["WGS 84",6378137,298.257223563,
            AUTHORITY["EPSG","7030"]],
        AUTHORITY["EPSG","6326"]],
    PRIMEM["Greenwich",0,
        AUTHORITY["EPSG","8901"]],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Geocentric X",OTHER],
    AXIS["Geocentric Y",OTHER],
    AXIS["Geocentric Z",NORTH],
    AUTHORITY["EPSG","4328"]]"#,
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_as_WKT2
// Upstream: test_crs.cpp crs.projectedCRS_as_WKT2_2019
// Upstream: test_crs.cpp crs.projectedCRS_as_WKT2_simplified
// Upstream: test_crs.cpp crs.projectedCRS_as_WKT2_2019_simplified
// Upstream: test_crs.cpp crs.projectedCRS_as_WKT1_GDAL
#[test]
fn projected_crs_are_written() {
    check(
        &projected(),
        &wkt2_2015(),
        r#"
PROJCRS["WGS 84 / UTM zone 31N",
    BASEGEODCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    CONVERSION["UTM zone 31N",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",3,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",0.9996,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",500000,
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
            LENGTHUNIT["metre",1]],
    ID["EPSG",32631]]"#,
    );
    check(
        &projected(),
        &wkt2_2019(),
        r#"
PROJCRS["WGS 84 / UTM zone 31N",
    BASEGEOGCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",4326]],
    CONVERSION["UTM zone 31N",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",3,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",0.9996,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",500000,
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
            LENGTHUNIT["metre",1]],
    ID["EPSG",32631]]"#,
    );
    check(
        &projected(),
        &version(Wkt2_2015Simplified),
        r#"
PROJCRS["WGS 84 / UTM zone 31N",
    BASEGEODCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563]],
        UNIT["degree",0.0174532925199433]],
    CONVERSION["UTM zone 31N",
        METHOD["Transverse Mercator"],
        PARAMETER["Latitude of natural origin",0],
        PARAMETER["Longitude of natural origin",3],
        PARAMETER["Scale factor at natural origin",0.9996],
        PARAMETER["False easting",500000],
        PARAMETER["False northing",0]],
    CS[Cartesian,2],
        AXIS["(E)",east],
        AXIS["(N)",north],
        UNIT["metre",1],
    ID["EPSG",32631]]"#,
    );
    check(
        &projected(),
        &version(Wkt2_2019Simplified),
        r#"
PROJCRS["WGS 84 / UTM zone 31N",
    BASEGEOGCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563]],
        UNIT["degree",0.0174532925199433]],
    CONVERSION["UTM zone 31N",
        METHOD["Transverse Mercator"],
        PARAMETER["Latitude of natural origin",0],
        PARAMETER["Longitude of natural origin",3],
        PARAMETER["Scale factor at natural origin",0.9996],
        PARAMETER["False easting",500000],
        PARAMETER["False northing",0]],
    CS[Cartesian,2],
        AXIS["(E)",east],
        AXIS["(N)",north],
        UNIT["metre",1],
    ID["EPSG",32631]]"#,
    );
    check(
        &projected(),
        &gdal(),
        r#"
PROJCS["WGS 84 / UTM zone 31N",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]],
    PROJECTION["Transverse_Mercator"],
    PARAMETER["latitude_of_origin",0],
    PARAMETER["central_meridian",3],
    PARAMETER["scale_factor",0.9996],
    PARAMETER["false_easting",500000],
    PARAMETER["false_northing",0],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH],
    AUTHORITY["EPSG","32631"]]"#,
    );
    check(
        &projected(),
        &gdal().with_axis_rule(WktAxisRule::Always),
        r#"
PROJCS["WGS 84 / UTM zone 31N",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]],
    PROJECTION["Transverse_Mercator"],
    PARAMETER["latitude_of_origin",0],
    PARAMETER["central_meridian",3],
    PARAMETER["scale_factor",0.9996],
    PARAMETER["false_easting",500000],
    PARAMETER["false_northing",0],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH],
    AUTHORITY["EPSG","32631"]]"#,
    );
}

// Upstream: test_crs.cpp datum.cs_with_MERIDIAN
#[test]
fn axes_with_meridians_are_written() {
    check(
        &system_with_meridians(),
        &wkt2_2015().with_ids(false),
        r#"
CS[Cartesian,2],
    AXIS["easting (X)",south,
        MERIDIAN[90,
            ANGLEUNIT["degree",0.0174532925199433]],
        ORDER[1],
        LENGTHUNIT["metre",1]],
    AXIS["northing (Y)",south,
        MERIDIAN[180,
            ANGLEUNIT["degree",0.0174532925199433]],
        ORDER[2],
        LENGTHUNIT["metre",1]]"#,
    );
}

// Upstream: test_crs.cpp crs.multiple_ID
#[test]
fn several_identifiers_are_written() {
    check(
        &crs_with_two_ids(),
        &version(Wkt2_2015Simplified),
        r#"
GEODCRS["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[Cartesian,3],
        AXIS["(X)",geocentricX],
        AXIS["(Y)",geocentricY],
        AXIS["(Z)",geocentricZ],
        UNIT["metre",1],
    ID["authorityA","codeA"],
    ID["authorityB","codeB"]]"#,
    );
}

// Upstream: test_crs.cpp crs.verticalCRS_as_WKT2
// Upstream: test_crs.cpp crs.verticalCRS_as_WKT1_GDAL
// Upstream: test_crs.cpp crs.verticalCRS_as_WKT1_ESRI
// Upstream: test_crs.cpp datum.vdatum_with_anchor
#[test]
fn vertical_crs_are_written() {
    check(
        &vertical(),
        &wkt2_2015(),
        r#"
VERTCRS["ODN height",
    VDATUM["Ordnance Datum Newlyn"],
    CS[vertical,1],
        AXIS["gravity-related height (H)",up,
            LENGTHUNIT["metre",1]],
    ID["EPSG",5701]]"#,
    );
    check(
        &vertical(),
        &gdal(),
        r#"
VERT_CS["ODN height",
    VERT_DATUM["Ordnance Datum Newlyn",2005,
        AUTHORITY["EPSG","5101"]],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Gravity-related height",UP],
    AUTHORITY["EPSG","5701"]]"#,
    );
    check(
        &vertical(),
        &esri(),
        r#"VERTCS["ODN_height",VDATUM["Ordnance_Datum_Newlyn"],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#,
    );
    check(
        &vertical_datum(),
        &wkt2_2015(),
        r#"
VDATUM["Ordnance Datum Newlyn",
    ANCHOR["my anchor"],
    ID["EPSG",5101]]"#,
    );
}

// Upstream: test_crs.cpp crs.compoundCRS_as_WKT2
// Upstream: test_crs.cpp crs.compoundCRS_as_WKT1_GDAL
#[test]
fn compound_crs_are_written() {
    check(
        &compound(),
        &wkt2_2015(),
        r#"
COMPOUNDCRS["horizontal + vertical",
    PROJCRS["WGS 84 / UTM zone 31N",
        BASEGEODCRS["WGS 84",
            DATUM["World Geodetic System 1984",
                ELLIPSOID["WGS 84",6378137,298.257223563,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]]],
        CONVERSION["UTM zone 31N",
            METHOD["Transverse Mercator",
                ID["EPSG",9807]],
            PARAMETER["Latitude of natural origin",0,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8801]],
            PARAMETER["Longitude of natural origin",3,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8802]],
            PARAMETER["Scale factor at natural origin",0.9996,
                SCALEUNIT["unity",1],
                ID["EPSG",8805]],
            PARAMETER["False easting",500000,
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
                LENGTHUNIT["metre",1]]],
    VERTCRS["ODN height",
        VDATUM["Ordnance Datum Newlyn"],
        CS[vertical,1],
            AXIS["gravity-related height (H)",up,
                LENGTHUNIT["metre",1]]],
    ID["codespace","code"]]"#,
    );
    check(
        &compound(),
        &gdal(),
        r#"
COMPD_CS["horizontal + vertical",
    PROJCS["WGS 84 / UTM zone 31N",
        GEOGCS["WGS 84",
            DATUM["WGS_1984",
                SPHEROID["WGS 84",6378137,298.257223563,
                    AUTHORITY["EPSG","7030"]],
                AUTHORITY["EPSG","6326"]],
            PRIMEM["Greenwich",0,
                AUTHORITY["EPSG","8901"]],
            UNIT["degree",0.0174532925199433,
                AUTHORITY["EPSG","9122"]],
            AUTHORITY["EPSG","4326"]],
        PROJECTION["Transverse_Mercator"],
        PARAMETER["latitude_of_origin",0],
        PARAMETER["central_meridian",3],
        PARAMETER["scale_factor",0.9996],
        PARAMETER["false_easting",500000],
        PARAMETER["false_northing",0],
        UNIT["metre",1,
            AUTHORITY["EPSG","9001"]],
        AXIS["Easting",EAST],
        AXIS["Northing",NORTH],
        AUTHORITY["EPSG","32631"]],
    VERT_CS["ODN height",
        VERT_DATUM["Ordnance Datum Newlyn",2005,
            AUTHORITY["EPSG","5101"]],
        UNIT["metre",1,
            AUTHORITY["EPSG","9001"]],
        AXIS["Gravity-related height",UP],
        AUTHORITY["EPSG","5701"]],
    AUTHORITY["codespace","code"]]"#,
    );
}

// Upstream: test_crs.cpp crs.boundCRS_to_WKT1
// Upstream: test_crs.cpp crs.incompatible_boundCRS_hubCRS_to_WKT1
// Upstream: test_crs.cpp crs.incompatible_boundCRS_transformation_to_WKT1
#[test]
fn bound_crs_are_written() {
    check(
        &bound(),
        &gdal(),
        r#"
PROJCS["my PROJCRS",
    GEOGCS["my GEOGCRS",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            TOWGS84[1,2,3,4,5,6,7],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Transverse_Mercator"],
    PARAMETER["latitude_of_origin",0],
    PARAMETER["central_meridian",3],
    PARAMETER["scale_factor",0.9996],
    PARAMETER["false_easting",500000],
    PARAMETER["false_northing",0],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH]]"#,
    );
    assert!(bound_to_another_hub().to_wkt(&gdal()).is_err());
    assert!(bound_without_method().to_wkt(&gdal()).is_err());
}

// Upstream: test_crs.cpp crs.derivedGeographicCRS_WKT2
// Upstream: test_crs.cpp crs.derivedGeographicCRS_WKT2_2019
// Upstream: test_crs.cpp crs.derivedGeographicCRS_WKT1
// Upstream: test_crs.cpp crs.derivedGeodeticCRS_WKT2
// Upstream: test_crs.cpp crs.derivedGeodeticCRS_WKT2_2019
// Upstream: test_crs.cpp crs.derivedGeodeticCRS_WKT1
#[test]
fn derived_geodetic_crs_are_written() {
    check(
        &derived_geographic(),
        &wkt2_2015(),
        r#"
GEODCRS["WMO Atlantic Pole",
    BASEGEODCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    DERIVINGCONVERSION["Atlantic pole",
        METHOD["Pole rotation"],
        PARAMETER["Latitude of rotated pole",52,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        PARAMETER["Longitude of rotated pole",-30,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        PARAMETER["Axis rotation",-25,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#,
    );
    check(
        &derived_geographic(),
        &wkt2_2019(),
        r#"
GEOGCRS["WMO Atlantic Pole",
    BASEGEOGCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",4326]],
    DERIVINGCONVERSION["Atlantic pole",
        METHOD["Pole rotation"],
        PARAMETER["Latitude of rotated pole",52,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        PARAMETER["Longitude of rotated pole",-30,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        PARAMETER["Axis rotation",-25,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#,
    );
    assert!(derived_geographic().to_wkt(&gdal()).is_err());
    check(
        &derived_geocentric(),
        &wkt2_2015(),
        r#"
GEODCRS["Derived geodetic CRS",
    BASEGEODCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    DERIVINGCONVERSION["Some conversion",
        METHOD["Some method"]],
    CS[Cartesian,3],
        AXIS["(X)",geocentricX,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(Y)",geocentricY,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(Z)",geocentricZ,
            ORDER[3],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    check(
        &derived_geocentric(),
        &wkt2_2019(),
        r#"
GEODCRS["Derived geodetic CRS",
    BASEGEOGCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",4326]],
    DERIVINGCONVERSION["Some conversion",
        METHOD["Some method"]],
    CS[Cartesian,3],
        AXIS["(X)",geocentricX,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(Y)",geocentricY,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(Z)",geocentricZ,
            ORDER[3],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    assert!(derived_geocentric().to_wkt(&gdal()).is_err());
}

// Upstream: test_crs.cpp crs.derivedProjectedCRS_WKT2_2019
// Upstream: test_crs.cpp crs.derivedProjectedCRS_WKT2_2015
#[test]
fn derived_projected_crs_are_written() {
    check(
        &derived_projected(),
        &wkt2_2019(),
        r#"
DERIVEDPROJCRS["derived projectedCRS",
    BASEPROJCRS["WGS 84 / UTM zone 31N",
        BASEGEOGCRS["WGS 84",
            DATUM["World Geodetic System 1984",
                ELLIPSOID["WGS 84",6378137,298.257223563,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]]],
        CONVERSION["UTM zone 31N",
            METHOD["Transverse Mercator",
                ID["EPSG",9807]],
            PARAMETER["Latitude of natural origin",0,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8801]],
            PARAMETER["Longitude of natural origin",3,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8802]],
            PARAMETER["Scale factor at natural origin",0.9996,
                SCALEUNIT["unity",1],
                ID["EPSG",8805]],
            PARAMETER["False easting",500000,
                LENGTHUNIT["metre",1],
                ID["EPSG",8806]],
            PARAMETER["False northing",0,
                LENGTHUNIT["metre",1],
                ID["EPSG",8807]]],
        ID["EPSG",32631]],
    DERIVINGCONVERSION["unnamed",
        METHOD["PROJ unimplemented"]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    assert!(derived_projected().to_wkt(&wkt2_2015()).is_err());
}

// Upstream: test_crs.cpp crs.dateTimeTemporalCRS_WKT2
// Upstream: test_crs.cpp crs.dateTimeTemporalCRS_WKT2_2019
// Upstream: test_crs.cpp crs.temporalCountCRSWithConvFactor_WKT2_2019
// Upstream: test_crs.cpp crs.temporalCountCRSWithoutConvFactor_WKT2_2019
// Upstream: test_crs.cpp crs.temporalMeasureCRSWithoutConvFactor_WKT2_2019
// Upstream: test_crs.cpp crs.DeriveTemporalCRS_WKT2
// Upstream: test_crs.cpp crs.DeriveTemporalCRS_WKT1
#[test]
fn temporal_crs_are_written() {
    check(
        &temporal(),
        &wkt2_2015(),
        r#"
TIMECRS["Temporal CRS",
    TDATUM["Gregorian calendar",
        TIMEORIGIN[0000-01-01]],
    CS[temporal,1],
        AXIS["time (T)",future]]"#,
    );
    assert!(temporal().to_wkt(&gdal()).is_err());
    check(
        &temporal(),
        &wkt2_2019(),
        r#"
TIMECRS["Temporal CRS",
    TDATUM["Gregorian calendar",
        CALENDAR["proleptic Gregorian"],
        TIMEORIGIN[0000-01-01]],
    CS[TemporalDateTime,1],
        AXIS["time (T)",future]]"#,
    );
    check(
        &milliseconds(),
        &wkt2_2019(),
        r#"
TIMECRS["GPS milliseconds",
    TDATUM["GPS time origin",
        CALENDAR["proleptic Gregorian"],
        TIMEORIGIN[1980-01-01T00:00:00.0Z]],
    CS[TemporalCount,1],
        AXIS["(T)",future,
            TIMEUNIT["milliseconds (ms)",0.001]]]"#,
    );
    check(
        &hours(),
        &wkt2_2019(),
        r#"
TIMECRS["Calendar hours from 1979-12-29",
    TDATUM["29 December 1979",
        CALENDAR["proleptic Gregorian"],
        TIMEORIGIN[1979-12-29T00]],
    CS[TemporalCount,1],
        AXIS["time",future,
            TIMEUNIT["hour"]]]"#,
    );
    check(
        &years(),
        &wkt2_2019(),
        r#"
TIMECRS["Decimal Years CE",
    TDATUM["Common Era",
        CALENDAR["proleptic Gregorian"],
        TIMEORIGIN[0000]],
    CS[TemporalMeasure,1],
        AXIS["decimal years (a)",future,
            TIMEUNIT["year"]]]"#,
    );
    check(
        &derived_temporal(),
        &wkt2_2019(),
        r#"
TIMECRS["Derived TemporalCRS",
    BASETIMECRS["Temporal CRS",
        TDATUM["Gregorian calendar",
            CALENDAR["proleptic Gregorian"],
            TIMEORIGIN[0000-01-01]]],
    DERIVINGCONVERSION["unnamed",
        METHOD["PROJ unimplemented"]],
    CS[TemporalDateTime,1],
        AXIS["time (T)",future]]"#,
    );
    assert!(derived_temporal().to_wkt(&gdal()).is_err());
}

// Upstream: test_crs.cpp crs.engineeringCRS_WKT2
// Upstream: test_crs.cpp crs.engineeringCRS_WKT1
// Upstream: test_crs.cpp crs.DerivedEngineeringCRS_WKT2
// Upstream: test_crs.cpp crs.DerivedEngineeringCRS_WKT1
#[test]
fn engineering_crs_are_written() {
    check(
        &engineering(),
        &wkt2_2015(),
        r#"
ENGCRS["Engineering CRS",
    EDATUM["Engineering datum"],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    check(
        &engineering(),
        &gdal(),
        r#"
LOCAL_CS["Engineering CRS",
    LOCAL_DATUM["Engineering datum",32767],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH]]"#,
    );
    check(
        &derived_engineering_crs(),
        &wkt2_2019(),
        r#"
ENGCRS["Derived EngineeringCRS",
    BASEENGCRS["Engineering CRS",
        EDATUM["Engineering datum"]],
    DERIVINGCONVERSION["unnamed",
        METHOD["PROJ unimplemented"]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    assert!(derived_engineering_crs().to_wkt(&wkt2_2015()).is_err());
    assert!(derived_engineering_crs().to_wkt(&gdal()).is_err());
}

// Upstream: test_crs.cpp crs.parametricCRS_WKT2
// Upstream: test_crs.cpp crs.parametricCRS_WKT1
// Upstream: test_crs.cpp crs.DerivedParametricCRS_WKT2
// Upstream: test_crs.cpp crs.DerivedParametricCRS_WKT1
#[test]
fn parametric_crs_are_written() {
    check(
        &parametric(),
        &wkt2_2015(),
        r#"
PARAMETRICCRS["Parametric CRS",
    PDATUM["Parametric datum"],
    CS[parametric,1],
        AXIS["pressure (hPa)",up,
            PARAMETRICUNIT["HectoPascal",100]]]"#,
    );
    assert!(parametric().to_wkt(&gdal()).is_err());
    check(
        &derived_parametric(),
        &wkt2_2019(),
        r#"
PARAMETRICCRS["Derived ParametricCRS",
    BASEPARAMCRS["Parametric CRS",
        PDATUM["Parametric datum"]],
    DERIVINGCONVERSION["unnamed",
        METHOD["PROJ unimplemented"]],
    CS[parametric,1],
        AXIS["pressure (hPa)",up,
            PARAMETRICUNIT["HectoPascal",100]]]"#,
    );
    assert!(derived_parametric().to_wkt(&gdal()).is_err());
}

// Upstream: test_crs.cpp crs.DerivedVerticalCRS_WKT2
// Upstream: test_crs.cpp crs.DerivedVerticalCRS_WKT1
// Upstream: test_crs.cpp crs.DerivedVerticalCRS_WKT1_when_simple_derivation
#[test]
fn derived_vertical_crs_are_written() {
    check(
        &derived_vertical(),
        &wkt2_2015(),
        r#"
VERTCRS["Derived vertCRS",
    BASEVERTCRS["ODN height",
        VDATUM["Ordnance Datum Newlyn",
            ID["EPSG",5101]]],
    DERIVINGCONVERSION["unnamed",
        METHOD["PROJ unimplemented"]],
    CS[vertical,1],
        AXIS["gravity-related height (H)",up,
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    assert!(derived_vertical().to_wkt(&gdal()).is_err());
    check(
        &vertical_in_feet(),
        &gdal(),
        r#"
VERT_CS["Derived vertCRS",
    VERT_DATUM["Ordnance Datum Newlyn",2005,
        AUTHORITY["EPSG","5101"]],
    UNIT["foot",0.3048,
        AUTHORITY["EPSG","9002"]],
    AXIS["Gravity-related height",UP]]"#,
    );
}

// Upstream: test_crs.cpp crs.GeographicCRS_datum_ensemble
#[test]
fn crs_with_datum_ensembles_are_written() {
    check(
        &geographic_ensemble(named("unnamed").with_id(Identifier::new("MY_CODESPACE", "MY_ID"))),
        &wkt2_2019(),
        r#"
GEOGCRS["unnamed",
    ENSEMBLE["unnamed",
        MEMBER["World Geodetic System 1984"],
        MEMBER["World Geodetic System 1984"],
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]],
        ENSEMBLEACCURACY[100]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]],
    ID["MY_CODESPACE","MY_ID"]]"#,
    );
    check(
        &geographic_ensemble(named("unnamed")),
        &wkt2_2019(),
        r#"
GEOGCRS["unnamed",
    ENSEMBLE["unnamed",
        MEMBER["World Geodetic System 1984",
            ID["EPSG",6326]],
        MEMBER["World Geodetic System 1984",
            ID["EPSG",6326]],
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1],
            ID["EPSG",7030]],
        ENSEMBLEACCURACY[100]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]]"#,
    );
}

// Upstream: test_datum.cpp datum.datum_with_ANCHOR
// Upstream: test_datum.cpp datum.datum_with_ANCHOREPOCH
// Upstream: test_datum.cpp datum.dynamic_geodetic_reference_frame
#[test]
fn geodetic_datums_are_written() {
    check(
        &geodetic_datum("WGS_1984 with anchor").with_anchor("My anchor"),
        &wkt2_2015(),
        r#"
DATUM["WGS_1984 with anchor",
    ELLIPSOID["WGS 84",6378137,298.257223563,
        LENGTHUNIT["metre",1],
        ID["EPSG",7030]],
    ANCHOR["My anchor"]]"#,
    );
    check(
        &geodetic_datum("my_datum").with_anchor_epoch(year(2002.5)),
        &wkt2_2019(),
        r#"
DATUM["my_datum",
    ELLIPSOID["WGS 84",6378137,298.257223563,
        LENGTHUNIT["metre",1],
        ID["EPSG",7030]],
    ANCHOREPOCH[2002.5]]"#,
    );
    check(
        &moving_geodetic_datum(),
        &wkt2_2015(),
        r#"
DATUM["test",
    ELLIPSOID["WGS 84",6378137,298.257223563,
        LENGTHUNIT["metre",1],
        ID["EPSG",7030]],
    ANCHOR["My anchor"]]"#,
    );
    check(
        &moving_geodetic_datum(),
        &wkt2_2019(),
        r#"
DYNAMIC[
    FRAMEEPOCH[2018.5],
    MODEL["My model"]],
DATUM["test",
    ELLIPSOID["WGS 84",6378137,298.257223563,
        LENGTHUNIT["metre",1],
        ID["EPSG",7030]],
    ANCHOR["My anchor"]]"#,
    );
}

// Upstream: test_datum.cpp datum.temporal_datum_WKT2
// Upstream: test_datum.cpp datum.temporal_datum_time_origin_non_ISO8601
// Upstream: test_datum.cpp datum.temporal_datum_WKT2_2019
// Upstream: test_datum.cpp datum.dynamic_vertical_reference_frame
// Upstream: test_datum.cpp datum.edatum
// Upstream: test_datum.cpp datum.pdatum
#[test]
fn other_datums_are_written() {
    check(
        &calendar("0000-01-01"),
        &wkt2_2015(),
        r#"
TDATUM["Gregorian calendar",
    TIMEORIGIN[0000-01-01]]"#,
    );
    assert!(calendar("0000-01-01").to_wkt(&gdal()).is_err());
    check(
        &calendar("0001 January 1st"),
        &wkt2_2015(),
        r#"
TDATUM["Gregorian calendar",
    TIMEORIGIN["0001 January 1st"]]"#,
    );
    check(
        &calendar("0000-01-01"),
        &wkt2_2019(),
        r#"
TDATUM["Gregorian calendar",
    CALENDAR["proleptic Gregorian"],
    TIMEORIGIN[0000-01-01]]"#,
    );
    check(
        &moving_vertical_datum(),
        &wkt2_2015(),
        r#"
VDATUM["test",
    ANCHOR["My anchor"]]"#,
    );
    check(
        &moving_vertical_datum(),
        &wkt2_2019(),
        r#"
DYNAMIC[
    FRAMEEPOCH[2018.5],
    MODEL["My model"]],
VDATUM["test",
    ANCHOR["My anchor"]]"#,
    );
    check(
        &EngineeringDatum::new(named("Engineering datum")).with_anchor("my anchor"),
        &wkt2_2015(),
        r#"
EDATUM["Engineering datum",
    ANCHOR["my anchor"]]"#,
    );
    check(
        &ParametricDatum::new(named("Parametric datum")).with_anchor("my anchor"),
        &wkt2_2015(),
        r#"
PDATUM["Parametric datum",
    ANCHOR["my anchor"]]"#,
    );
}

// Upstream: test_datum.cpp datum.datum_ensemble
// Upstream: test_datum.cpp datum.datum_ensemble_vertical
#[test]
fn datum_ensembles_are_written() {
    check(
        &geodetic_ensemble(),
        &wkt2_2019(),
        r#"
ENSEMBLE["test",
    MEMBER["World Geodetic System 1984",
        ID["EPSG",6326]],
    MEMBER["other datum"],
    ELLIPSOID["WGS 84",6378137,298.257223563,
        LENGTHUNIT["metre",1],
        ID["EPSG",7030]],
    ENSEMBLEACCURACY[100]]"#,
    );
    check(
        &geodetic_ensemble(),
        &wkt2_2015(),
        r#"
DATUM["test",
    ELLIPSOID["WGS 84",6378137,298.257223563,
        LENGTHUNIT["metre",1],
        ID["EPSG",7030]]]"#,
    );
    check(
        &vertical_ensemble(),
        &wkt2_2019(),
        r#"
ENSEMBLE["unnamed",
    MEMBER["vdatum1"],
    MEMBER["vdatum2"],
    ENSEMBLEACCURACY[100]]"#,
    );
}

// Upstream: test_crs.cpp crs.alterParametersLinearUnit
#[test]
fn units_of_parameters_are_written() {
    let unit = UnitOfMeasure::new("my unit", 2.0, UnitKind::Unknown);
    let write = |converts| {
        let crs = projected().with_parameter_unit(&unit, converts);
        crs.to_wkt(&wkt2_2015().with_multi_line(false)).unwrap()
    };
    let kept = write(false);
    assert!(kept.contains(r#"PARAMETER["Longitude of natural origin",3"#));
    assert!(kept.contains(r#"PARAMETER["False easting",500000,UNIT["my unit",2]"#));
    assert!(write(true).contains(r#"PARAMETER["False easting",250000,UNIT["my unit",2]"#));
}

// Upstream: test_crs.cpp crs.boundCRS_to_WKT2
#[test]
fn bound_crs_contain_both_crs_and_the_transformation() {
    let wkt = |object: &Crs| {
        let text = object.to_wkt(&wkt2_2015()).unwrap();
        text.replace([' ', '\n'], "")
    };
    let crs = bound();
    let expected = [
        &format!("BOUNDCRS[SOURCECRS[{}],", wkt(crs.base())),
        &format!("TARGETCRS[{}],", wkt(&GeodeticCrs::epsg_4326().into())),
        "ABRIDGEDTRANSFORMATION[\"TransformationfrommyGEOGCRStoWGS84\",",
        "METHOD[\"PositionVectortransformation(geog2Ddomain)\",ID[\"EPSG\",9606]],",
        "PARAMETER[\"X-axistranslation\",1,ID[\"EPSG\",8605]],",
        "PARAMETER[\"Y-axistranslation\",2,ID[\"EPSG\",8606]],",
        "PARAMETER[\"Z-axistranslation\",3,ID[\"EPSG\",8607]],",
        "PARAMETER[\"X-axisrotation\",4,ID[\"EPSG\",8608]],",
        "PARAMETER[\"Y-axisrotation\",5,ID[\"EPSG\",8609]],",
        "PARAMETER[\"Z-axisrotation\",6,ID[\"EPSG\",8610]],",
        "PARAMETER[\"Scaledifference\",1.000007,ID[\"EPSG\",8611]]]]",
    ]
    .concat();
    assert_text(&wkt(&crs.into()), &expected);
}

// Upstream: test_c_api.cpp CApi.proj_as_wkt
#[test]
fn options_change_the_text() {
    let crs = GeodeticCrs::epsg_4326();
    let write = |options: WktOptions| crs.to_wkt(&options).unwrap();
    assert!(!write(gdal().with_multi_line(false)).contains('\n'));
    assert!(write(gdal().with_indentation(2)).contains("\n  DATUM"));
    let has_axes = |rule| write(gdal().with_axis_rule(rule)).contains("AXIS");
    assert!(!has_axes(WktAxisRule::Never));
    assert!(!has_axes(WktAxisRule::EpsgStyle));
    assert!(has_axes(WktAxisRule::Always));

    let crs = GeodeticCrs::epsg_4979();
    let write = |options: WktOptions| crs.to_wkt(&options);
    assert!(write(gdal()).is_err());
    let lenient = write(gdal().with_strict(false)).unwrap();
    assert!(lenient.starts_with(r#"GEOGCS["WGS 84""#));
    let compound = write(gdal().with_ellipsoidal_height_as_vertical_crs(true)).unwrap();
    assert!(compound.starts_with(r#"COMPD_CS["WGS 84 + Ellipsoid (metre)""#));
    assert!(write(esri()).unwrap().contains("LINUNIT"));
    assert!(
        write(esri().with_linear_unit_node(false)).map_or(true, |text| !text.contains("LINUNIT"))
    );
}

#[test]
fn options_can_be_read() {
    let options = gdal();
    assert!(options.is_strict());
    assert!(!options.with_strict(false).is_strict());
    let options = gdal();
    assert!(!options.allows_ellipsoidal_height_as_vertical_crs());
    let options = options.with_ellipsoidal_height_as_vertical_crs(true);
    assert!(options.allows_ellipsoidal_height_as_vertical_crs());
    assert!(!options.allows_linear_unit_node());
    assert!(esri().allows_linear_unit_node());
    let without = esri().with_linear_unit_node(false);
    assert!(!without.allows_linear_unit_node());
}
