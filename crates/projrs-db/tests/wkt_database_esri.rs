//! WKT of projected CRSs that needs the catalog. Texts and expected values
//! come from upstream's `test_io.cpp`.

// Upstream: PROJ/test/unit/test_io.cpp

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;
mod read_text;

use export::{esri, options};
use projrs_core::catalog::{AuthorityCode, Catalog as _};
use projrs_core::conversion::ParameterValue;
use projrs_core::coordinate_system::AxisDirection;
use projrs_core::crs::{Crs, ProjectedCrs};
use projrs_core::identification::IdentifyCatalog;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_db::identify::AuthorityCatalog;
use read_text::{Catalog, catalogs, crs, datum_ids, datum_name, projected, wkt};

fn read(catalog: &Catalog, text: &str) -> ProjectedCrs {
    projected(crs(wkt(catalog, text)))
}

#[track_caller]
fn written(crs: &ProjectedCrs, version: WktVersion) -> String {
    crs.to_wkt(&WktOptions::new(version)).unwrap()
}

/// Reads with warnings instead of errors.
fn read_leniently(catalog: &Catalog, text: &str, unsets: bool) -> (ProjectedCrs, usize) {
    let reader = WktReader::new()
        .with_catalog(catalog)
        .with_unset_identifiers(unsets);
    let outcome = reader.with_strict(false).read_crs(text).unwrap();
    (projected(outcome.value), outcome.warnings.len())
}

fn method(crs: &ProjectedCrs) -> &str {
    crs.conversion().method().properties().name()
}

/// The direction and abbreviation of both axes.
fn axes(crs: &ProjectedCrs) -> Vec<(AxisDirection, &str)> {
    let axes = crs.coordinate_system().axes().iter();
    axes.map(|axis| (axis.direction(), axis.abbreviation()))
        .collect()
}

fn epsg_codes(properties: &projrs_core::object::ObjectProperties) -> Vec<(&str, &str)> {
    let ids = properties.identifiers().iter();
    ids.map(|id| (id.code_space().unwrap_or_default(), id.code()))
        .collect()
}

/// Upstream's `checkProjected` with its `checkEPSG_4326`.
#[track_caller]
fn check_utm_31n(crs: &ProjectedCrs) {
    assert_eq!(crs.properties().name(), "WGS 84 / UTM zone 31N");
    assert_eq!(epsg_codes(crs.properties()), [("EPSG", "32631")]);

    let base = crs.base();
    assert!(base.is_geographic());
    assert_eq!(epsg_codes(base.properties()), [("EPSG", "4326")]);
    assert_eq!(base.properties().name(), "WGS 84");
    let axes = base.coordinate_system().axes();
    assert_eq!(axes.len(), 2);
    for (axis, names, abbreviation, direction) in [
        (
            &axes[0],
            ["Latitude", "Geodetic latitude"],
            "lat",
            AxisDirection::North,
        ),
        (
            &axes[1],
            ["Longitude", "Geodetic longitude"],
            "lon",
            AxisDirection::East,
        ),
    ] {
        assert!(names.contains(&axis.properties().name()));
        assert_eq!(axis.abbreviation().to_lowercase(), abbreviation);
        assert_eq!(axis.direction(), direction);
    }
    assert_eq!(datum_ids(base), [("EPSG", "6326")]);
    assert_eq!(datum_name(base), "World Geodetic System 1984");
    let ellipsoid = base.ellipsoid();
    assert_eq!(ellipsoid.semi_major_axis().value(), 6_378_137.0);
    assert_eq!(ellipsoid.semi_major_axis().unit(), &UnitOfMeasure::METRE);
    assert_eq!(ellipsoid.inverse_flattening(), Some(298.257_223_563));
    assert_eq!(epsg_codes(ellipsoid.properties()), [("EPSG", "7030")]);
    assert_eq!(ellipsoid.properties().name(), "WGS 84");

    let conversion = crs.conversion();
    assert_eq!(conversion.properties().name(), "UTM zone 31N");
    assert_eq!(method(crs), "Transverse Mercator");
    let expected = [
        ("Latitude of natural origin", UnitOfMeasure::DEGREE, 0.0),
        ("Longitude of natural origin", UnitOfMeasure::DEGREE, 3.0),
        (
            "Scale factor at natural origin",
            UnitOfMeasure::SCALE_UNITY,
            0.9996,
        ),
        ("False easting", UnitOfMeasure::METRE, 500_000.0),
        ("False northing", UnitOfMeasure::METRE, 0.0),
    ];
    assert_eq!(conversion.values().len(), expected.len());
    for (value, (name, unit, number)) in conversion.values().iter().zip(expected) {
        assert_eq!(value.parameter.properties().name(), name);
        let ParameterValue::Measure(measure) = &value.value else {
            panic!("not a measure: {value:?}");
        };
        assert_eq!(measure.unit(), &unit);
        assert_eq!(measure.value(), number);
    }

    let axes = crs.coordinate_system().axes();
    assert_eq!(axes.len(), 2);
    assert_eq!(axes[0].properties().name(), "Easting");
    assert_eq!(axes[0].abbreviation(), "E");
    assert_eq!(axes[0].direction(), AxisDirection::East);
    assert_eq!(axes[1].properties().name(), "Northing");
    assert_eq!(axes[1].abbreviation(), "N");
    assert_eq!(axes[1].direction(), AxisDirection::North);
}

// Upstream: test_io.cpp wkt_parse.wkt1_projected
#[test]
fn wkt1_projected_with_the_catalog() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["WGS 84 / UTM zone 31N",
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
    AXIS["(E)",East],
    AXIS["(N)",NORTH],
    AUTHORITY["EPSG","32631"]]"#,
        );
        check_utm_31n(&crs);
        assert!(!crs.base().properties().identifiers().is_empty());
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_projected_wrong_axis_geogcs
#[test]
fn base_axes_that_differ_from_the_authority() {
    for catalog in catalogs() {
        let text = r#"PROJCS["WGS 84 / UTM zone 31N",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AXIS["longitude",EAST],
        AXIS["latitude",NORTH],
        AUTHORITY["EPSG","4326"]],
    PROJECTION["Transverse_Mercator"],
    PARAMETER["latitude_of_origin",0],
    PARAMETER["central_meridian",3],
    PARAMETER["scale_factor",0.9996],
    PARAMETER["false_easting",500000],
    PARAMETER["false_northing",0],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AUTHORITY["EPSG","32631"]]"#;
        let (crs, warnings) = read_leniently(&catalog, text, true);
        assert!(warnings > 0);
        assert!(crs.base().properties().identifiers().is_empty());
        let axes = crs.base().coordinate_system().axes();
        assert_eq!(axes.len(), 2);
        assert_eq!(axes[0].direction(), AxisDirection::East);
        assert_eq!(axes[1].direction(), AxisDirection::North);

        let (crs, warnings) = read_leniently(&catalog, text, false);
        assert_eq!(warnings, 0);
        assert!(!crs.base().properties().identifiers().is_empty());
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_projected_wrong_angular_unit
#[test]
fn base_unit_that_differs_from_the_authority() {
    const GRAD: f64 = std::f64::consts::PI / 200.0;
    for catalog in catalogs() {
        let text = r#"PROJCS["Merchich / Nord Maroc",    GEOGCS["Merchich",        DATUM["Merchich",            SPHEROID["Clarke 1880 (IGN)",6378249.2,293.466021293627]],        PRIMEM["Greenwich",0],        UNIT["grad",0.015707963267949,            AUTHORITY["EPSG","9105"]],        AUTHORITY["EPSG","4261"]],    PROJECTION["Lambert_Conformal_Conic_1SP"],    PARAMETER["latitude_of_origin",37],    PARAMETER["central_meridian",-6],    PARAMETER["scale_factor",0.999625769],    PARAMETER["false_easting",500000],    PARAMETER["false_northing",300000],    UNIT["metre",1,        AUTHORITY["EPSG","9001"]],    AXIS["Easting",EAST],    AXIS["Northing",NORTH]]"#;
        for unsets in [true, false] {
            let (crs, warnings) = if unsets {
                read_leniently(&catalog, text, true)
            } else {
                // The reader of this block is strict.
                let reader = WktReader::new()
                    .with_catalog(&catalog)
                    .with_unset_identifiers(false);
                let outcome = reader.read_crs(text).unwrap();
                (projected(outcome.value), outcome.warnings.len())
            };
            assert_eq!(warnings > 0, unsets);
            assert_eq!(crs.base().properties().identifiers().is_empty(), unsets);
            let axes = crs.base().coordinate_system().axes();
            assert_eq!(axes.len(), 2);
            assert!((axes[0].unit().conversion_to_si() - GRAD).abs() < 1e-10);
        }
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_Mercator_1SP_without_scale_factor
#[test]
fn mercator_without_scale_factor() {
    for catalog in catalogs() {
        let text = r#"PROJCS["unnamed",
    GEOGCS["WGS 84",
        DATUM["unknown",
            SPHEROID["WGS84",6378137,298.257223563]],
        PRIMEM["Greenwich",0],
        UNIT["degree",0.0174532925199433]],
    PROJECTION["Mercator_1SP"],
    PARAMETER["central_meridian",0],
    PARAMETER["false_easting",0],
    PARAMETER["false_northing",0],
    UNIT["Meter",1],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH]]"#;
        let (crs, warnings) = read_leniently(&catalog, text, true);
        assert!(warnings > 0);
        let exported = written(&crs, WktVersion::Wkt1Gdal);
        let parameter = r#"PARAMETER["scale_factor",1]"#;
        assert!(exported.contains(parameter), "{exported}");
        let proj = crs.to_proj_string(&ProjStringOptions::new()).unwrap();
        assert_eq!(
            proj,
            r#"+proj=merc +lon_0=0 +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs"#
        );
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_gauss_kruger
#[test]
fn esri_gauss_kruger() {
    for catalog in catalogs() {
        let text = r#"PROJCS["ETRS_1989_UWPP_2000_PAS_8",GEOGCS["GCS_ETRS_1989",DATUM["D_ETRS_1989",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Gauss_Kruger"],PARAMETER["False_Easting",8500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",24.0],PARAMETER["Scale_Factor",0.999923],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]]"#;
        let crs = read(&catalog, text);
        assert_eq!(crs.base().properties().name(), "ETRS89");
        assert_eq!(esri(&catalog, &crs.into()), text);
        let found = catalog.crs(&AuthorityCode::new("ESRI", "102177")).unwrap();
        assert_eq!(esri(&catalog, &found), text);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_goode_homolosine_without_option_0
#[test]
fn esri_goode_homolosine() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["unknown",GEOGCS["GCS_unknown",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Goode_Homolosine"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",0.0],UNIT["Meter",1.0]]"#,
        );
        assert_eq!(method(&crs), "Goode Homolosine");
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_krovak_south_west
#[test]
fn esri_krovak_south_west() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["S-JTSK_Krovak",GEOGCS["GCS_S_JTSK",DATUM["D_S_JTSK",SPHEROID["Bessel_1841",6377397.155,299.1528128]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Krovak"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Pseudo_Standard_Parallel_1",78.5],PARAMETER["Scale_Factor",0.9999],PARAMETER["Azimuth",30.28813975277778],PARAMETER["Longitude_Of_Center",24.83333333333333],PARAMETER["Latitude_Of_Center",49.5],PARAMETER["X_Scale",1.0],PARAMETER["Y_Scale",1.0],PARAMETER["XY_Plane_Rotation",0.0],UNIT["Meter",1.0]]"#,
        );
        assert_eq!(method(&crs), "Krovak");
        let expected = r#"PROJCRS["S-JTSK / Krovak",
    BASEGEODCRS["S-JTSK",
        DATUM["System of the Unified Trigonometrical Cadastral Network",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]],
            ID["EPSG",6156]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["Degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Krovak",
            ID["EPSG",9819]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397527778,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["southing",south,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["westing",west,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#;
        assert_eq!(written(&crs, WktVersion::Wkt2_2015), expected);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_krovak_east_north_non_standard_likely_from_GDAL_wkt1
#[test]
fn esri_krovak_east_north() {
    for catalog in catalogs() {
        let text = r#"PROJCS["S_JTSK_Krovak_East_North",GEOGCS["GCS_S-JTSK",DATUM["D_S_JTSK",SPHEROID["Bessel_1841",6377397.155,299.1528128]],PRIMEM["Greenwich",0],UNIT["Degree",0.017453292519943295]],PROJECTION["Krovak"],PARAMETER["latitude_of_center",49.5],PARAMETER["longitude_of_center",24.83333333333333],PARAMETER["azimuth",30.2881397527778],PARAMETER["pseudo_standard_parallel_1",78.5],PARAMETER["scale_factor",0.9999],PARAMETER["false_easting",0],PARAMETER["false_northing",0],UNIT["Meter",1]]"#;
        let crs = read(&catalog, text);
        assert_eq!(method(&crs), "Krovak (North Orientated)");
        let expected = r#"PROJCRS["S_JTSK_Krovak_East_North",
    BASEGEODCRS["GCS_S-JTSK",
        DATUM["System of the Unified Trigonometrical Cadastral Network",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]],
            ID["EPSG",6156]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["Degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Krovak (North Orientated)",
            ID["EPSG",1041]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397527778,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#;
        assert_eq!(written(&crs, WktVersion::Wkt2_2015), expected);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_normalize_unit
#[test]
fn esri_unit_name() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["Accra_Ghana_Grid",GEOGCS["GCS_Accra",DATUM["D_Accra",SPHEROID["War_Office",6378300.0,296.0]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",900000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",-1.0],PARAMETER["Scale_Factor",0.99975],PARAMETER["Latitude_Of_Origin",4.666666666666667],UNIT["Foot_Gold_Coast",0.3047997101815088]]"#,
        );
        let axis = &crs.coordinate_system().axes()[0];
        assert_eq!(axis.unit().name(), "Gold Coast foot");
    }
}

/// An Esri CRS around a pole: its name, axes, and the same text again.
#[track_caller]
fn check_pole(text: &str, name: &str, direction: AxisDirection) {
    for catalog in catalogs() {
        let crs = read(&catalog, text);
        assert_eq!(crs.properties().name(), name);
        assert_eq!(axes(&crs), [(direction, "E"), (direction, "N")]);
        assert_eq!(esri(&catalog, &crs.into()), text);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_ups_north
#[test]
fn esri_ups_north() {
    let text = r#"PROJCS["UPS_North",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Stereographic"],PARAMETER["False_Easting",2000000.0],PARAMETER["False_Northing",2000000.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Scale_Factor",0.994],PARAMETER["Latitude_Of_Origin",90.0],UNIT["Meter",1.0]]"#;
    check_pole(text, "WGS 84 / UPS North (N,E)", AxisDirection::South);
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_ups_south
#[test]
fn esri_ups_south() {
    let text = r#"PROJCS["UPS_South",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Stereographic"],PARAMETER["False_Easting",2000000.0],PARAMETER["False_Northing",2000000.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Scale_Factor",0.994],PARAMETER["Latitude_Of_Origin",-90.0],UNIT["Meter",1.0]]"#;
    check_pole(text, "WGS 84 / UPS South (N,E)", AxisDirection::North);
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_wgs_1984_ups_north_E_N
#[test]
fn esri_ups_north_east_north() {
    let text = r#"PROJCS["WGS_1984_UPS_North_(E-N)",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Polar_Stereographic_Variant_A"],PARAMETER["False_Easting",2000000.0],PARAMETER["False_Northing",2000000.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Scale_Factor",0.994],PARAMETER["Latitude_Of_Origin",90.0],UNIT["Meter",1.0]]"#;
    check_pole(text, "WGS 84 / UPS North (E,N)", AxisDirection::South);
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_wgs_1984_ups_south_E_N
#[test]
fn esri_ups_south_east_north() {
    let text = r#"PROJCS["WGS_1984_UPS_South_(E-N)",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Polar_Stereographic_Variant_A"],PARAMETER["False_Easting",2000000.0],PARAMETER["False_Northing",2000000.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Scale_Factor",0.994],PARAMETER["Latitude_Of_Origin",-90.0],UNIT["Meter",1.0]]"#;
    check_pole(text, "WGS 84 / UPS South (E,N)", AxisDirection::North);
}

// Upstream: test_io.cpp wkt_parse.wkt1_lcc_1sp_without_1sp_suffix
#[test]
fn lcc_without_1sp_suffix() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["TWM-Madison Co LDP",GEOGCS["WGS 1984",DATUM["WGS 1984",SPHEROID["World Geodetic System 1984",6378137,298.257223563]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["Degree",0.01745329251994,AUTHORITY["EPSG","9102"]],AXIS["Long",EAST],AXIS["Lat",NORTH]],PROJECTION["Lambert_Conformal_Conic"],PARAMETER["False_Easting",103000.0000035],PARAMETER["False_Northing",79000.00007055],PARAMETER["Latitude_Of_Origin",38.83333333333],PARAMETER["Central_Meridian",-89.93333333333],PARAMETER["Scale_Factor",1.000019129],UNIT["Foot_US",0.3048006096012,AUTHORITY["EPSG","9003"]],AXIS["East",EAST],AXIS["North",NORTH]]"#,
        );
        assert_eq!(method(&crs), "Lambert Conic Conformal (1SP)");
    }
}

/// The first identified entry of all authorities.
#[track_caller]
fn check_identified(catalog: &Catalog, crs: &ProjectedCrs, code: i32, confidence: u8) {
    let entries = AuthorityCatalog::all(catalog);
    let found = crs
        .identify(Some(&entries as &dyn IdentifyCatalog))
        .unwrap();
    assert_eq!(found[0].crs.properties().epsg_code(), Some(code));
    assert_eq!(found[0].confidence, confidence);
}

// Upstream: test_io.cpp wkt_parse.wkt1_oracle
#[test]
fn oracle_lambert() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["RGF93 / Lambert-93", GEOGCS [ "RGF93", DATUM ["Reseau Geodesique Francais 1993 (EPSG ID 6171)", SPHEROID ["GRS 1980 (EPSG ID 7019)", 6378137.0, 298.257222101]], PRIMEM [ "Greenwich", 0.000000000 ], UNIT ["Decimal Degree", 0.0174532925199433]], PROJECTION ["Lambert Conformal Conic"], PARAMETER ["Latitude_Of_Origin", 46.5], PARAMETER ["Central_Meridian", 3.0], PARAMETER ["Standard_Parallel_1", 49.0], PARAMETER ["Standard_Parallel_2", 44.0], PARAMETER ["False_Easting", 700000.0], PARAMETER ["False_Northing", 6600000.0], UNIT ["Meter", 1.0]]"#,
        );
        assert_eq!(datum_name(crs.base()), "Reseau Geodesique Francais 1993");
        assert_eq!(datum_ids(crs.base()), [("EPSG", "6171")]);
        assert_eq!(method(&crs), "Lambert Conic Conformal (2SP)");
        check_identified(&catalog, &crs, 2154, 90);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_oracle_albers_conical_equal_area
#[test]
fn oracle_albers() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["NAD83 / BC Albers",GEOGCS["NAD83",DATUM["North_American_Datum_1983",SPHEROID["GRS 1980",6378137,298.257222101,AUTHORITY["EPSG","7019"]],AUTHORITY["EPSG","6269"]],PRIMEM["Greenwich",0],UNIT["Decimal Degree",0.0174532925199433]],PROJECTION["Albers_Conical_Equal_Area"],PARAMETER["Latitude_Of_Origin",45],PARAMETER["Central_Meridian",-126],PARAMETER["Standard_Parallel_1",50],PARAMETER["Standard_Parallel_2",58.5],PARAMETER["False_Easting",1000000],PARAMETER["False_Northing",0],UNIT["Meter",1],AXIS["Easting",EAST],AXIS["Northing",NORTH]]"#,
        );
        assert_eq!(method(&crs), "Albers Equal Area");
        check_identified(&catalog, &crs, 3005, 100);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_pseudo_wkt1_gdal_pseudo_wkt1_esri
#[test]
fn mix_of_gdal_and_esri() {
    for catalog in catalogs() {
        let crs = read(
            &catalog,
            r#"PROJCS["Equidistant_Cylindrical",GEOGCS["WGS 84",DATUM["wgs_1984",SPHEROID["WGS 84",6378137,298.257223563,AUTHORITY["EPSG","7030"]],AUTHORITY["EPSG","6326"]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["degree",0.0174532925199433,AUTHORITY["EPSG","9102"]],AUTHORITY["EPSG","4326"]],PROJECTION["Equidistant_Cylindrical"],PARAMETER["false_easting",0],PARAMETER["false_northing",0],PARAMETER["central_meridian",0],PARAMETER["standard_parallel_1",37],UNIT["Meter",1,AUTHORITY["EPSG","9001"]],AXIS["Easting",EAST],AXIS["Northing",NORTH]]"#,
        );
        assert_eq!(method(&crs), "Equidistant Cylindrical");
        assert_eq!(crs.conversion().method().epsg_code(), Some(1028));
    }
}

// Upstream: test_io.cpp wkt_parse.implicit_compound_CRS_ESRI
#[test]
fn esri_compound_crs() {
    for catalog in catalogs() {
        let text = r#"PROJCS["NAD_1983_2011_StatePlane_Colorado_Central_FIPS_0502_Ft_US",GEOGCS["GCS_NAD_1983_2011",DATUM["D_NAD_1983_2011",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Lambert_Conformal_Conic"],PARAMETER["False_Easting",3000000.00031608],PARAMETER["False_Northing",999999.999996],PARAMETER["Central_Meridian",-105.5],PARAMETER["Standard_Parallel_1",38.45],PARAMETER["Standard_Parallel_2",39.75],PARAMETER["Latitude_Of_Origin",37.8333333333333],UNIT["US survey foot",0.304800609601219]],VERTCS["CGVD2013_height",VDATUM["Canadian_Geodetic_Vertical_Datum_of_2013"],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        let value = crs(wkt(&catalog, text));
        let Crs::Compound(compound) = &value else {
            panic!("not a compound CRS");
        };
        let name = r#"NAD83(2011) / Colorado Central (ftUS) + CGVD2013(CGG2013) height"#;
        assert_eq!(compound.properties().name(), name);
        assert_eq!(esri(&catalog, &value), text);
    }
}

// Upstream: test_io.cpp wkt_parse.implicit_compound_CRS_geographic_with_ellipsoidal_height_ESRI
#[test]
fn esri_geographic_crs_with_height() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],VERTCS["WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        let value = crs(wkt(&catalog, text));
        let Crs::Geodetic(geographic) = &value else {
            panic!("not a geographic CRS");
        };
        assert_eq!(geographic.coordinate_system().axes().len(), 3);
        let options = options(&catalog, WktVersion::Wkt1Esri).with_linear_unit_node(false);
        assert_eq!(value.to_wkt(&options).unwrap(), text);
    }
}

// Upstream: test_io.cpp wkt_parse.implicit_compound_CRS_projected_with_ellipsoidal_height_ESRI
#[test]
fn esri_projected_crs_with_height() {
    for catalog in catalogs() {
        let text = r#"PROJCS["WGS_1984_UTM_Zone_31N",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",3.0],PARAMETER["Scale_Factor",0.9996],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]],VERTCS["WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        let crs = read(&catalog, text);
        assert_eq!(crs.coordinate_system().axes().len(), 3);
        assert_eq!(esri(&catalog, &crs.into()), text);
    }
}

// Upstream: test_io.cpp wkt_parse.VERTCS_with_ellipsoidal_height_ESRI
#[test]
fn esri_ellipsoidal_height() {
    for catalog in catalogs() {
        let text = r#"VERTCS["WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        let value = crs(wkt(&catalog, text));
        let expected = r#"VERT_CS["WGS_1984",
    VERT_DATUM["World Geodetic System 1984",2002],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["ellipsoidal height",UP]]"#;
        let exported = value.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal));
        assert_eq!(exported.unwrap(), expected);
        assert_eq!(esri(&catalog, &value), text);
    }
}
