//! Objects from WKT, as upstream's C functions make them. Texts and expected
//! values come from upstream's `test_c_api.cpp`.

// Upstream: PROJ/test/unit/test_c_api.cpp
// Upstream: PROJ/src/iso19111/c_api.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;

use export::{Objects, esri, with_catalogs};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::wkt::{ReadReport, WktExport, WktObject, WktOptions, WktReader, WktVersion};

/// The reader of `proj_create_from_wkt`, which is not strict unless the option
/// `STRICT` says so.
fn reader(catalog: &Objects) -> WktReader<'_> {
    WktReader::new().with_catalog(catalog).with_strict(false)
}

/// Whether upstream's warning list would have entries.
fn has_warnings(report: &ReadReport) -> bool {
    !report.warnings.is_empty() || !report.parameter_problems.is_empty()
}

// Upstream: test_c_api.cpp CApi.proj_create_from_wkt
#[test]
fn proj_create_from_wkt() {
    with_catalogs(|catalog| {
        // Without the lists, and with them: an error, and no warnings.
        assert!(reader(catalog).read_with_report("invalid").is_err());

        // `WKTFormatter::create()` writes WKT2:2019.
        let wgs84 = Crs::from(GeodeticCrs::epsg_4326())
            .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
            .unwrap();
        let report = reader(catalog).read_with_report(&wgs84).unwrap();
        assert!(!has_warnings(&report), "{report:?}");
        assert_eq!(report.grammar_errors, []);

        // A text where an authority belongs: only the grammar sees it. The
        // default is the same as `STRICT=NO`.
        let unused = "GEOGCS[\"WGS 84\",\n    DATUM[\"WGS_1984\",\n        SPHEROID[\"WGS 84\",6378137,298.257223563,\"unused\"]],\n    PRIMEM[\"Greenwich\",0],\n    UNIT[\"degree\",0.0174532925199433]]";
        let report = reader(catalog).read_with_report(unused).unwrap();
        assert!(!has_warnings(&report), "{report:?}");
        assert_eq!(report.grammar_errors.len(), 1);
        // `STRICT=YES` refuses it.
        assert!(
            reader(catalog)
                .with_strict(true)
                .read_with_report(unused)
                .is_err()
        );

        let merchich = "PROJCS[\"Merchich / Nord Maroc\",    GEOGCS[\"Merchich\",        DATUM[\"Merchich\",            SPHEROID[\"Clarke 1880 (IGN)\",6378249.2,293.466021293627]],        PRIMEM[\"Greenwich\",0],        UNIT[\"grad\",0.015707963267949,            AUTHORITY[\"EPSG\",\"9105\"]],        AUTHORITY[\"EPSG\",\"4261\"]],    PROJECTION[\"Lambert_Conformal_Conic_1SP\"],    PARAMETER[\"latitude_of_origin\",37],    PARAMETER[\"central_meridian\",-6],    PARAMETER[\"scale_factor\",0.999625769],    PARAMETER[\"false_easting\",500000],    PARAMETER[\"false_northing\",300000],    UNIT[\"metre\",1,        AUTHORITY[\"EPSG\",\"9001\"]],    AXIS[\"Easting\",EAST],    AXIS[\"Northing\",NORTH]]";
        // `UNSET_IDENTIFIERS_IF_INCOMPATIBLE_DEF=NO`.
        let report = reader(catalog)
            .with_unset_identifiers(false)
            .read_with_report(merchich)
            .unwrap();
        assert!(!has_warnings(&report), "{report:?}");
        assert_eq!(report.grammar_errors, []);
        // `UNSET_IDENTIFIERS_IF_INCOMPATIBLE_DEF=YES`.
        let report = reader(catalog).read_with_report(merchich).unwrap();
        assert!(has_warnings(&report));
        assert_eq!(report.grammar_errors, []);

        // Missing projection parameters.
        let missing = "PROJCS[\"test\",\n  GEOGCS[\"WGS 84\",\n    DATUM[\"WGS_1984\",\n        SPHEROID[\"WGS 84\",6378137,298.257223563]],\n    PRIMEM[\"Greenwich\",0],\n    UNIT[\"degree\",0.0174532925199433]],\n  PROJECTION[\"Transverse_Mercator\"],\n  PARAMETER[\"latitude_of_origin\",31],\n  UNIT[\"metre\",1]]";
        let report = reader(catalog).read_with_report(missing).unwrap();
        assert!(has_warnings(&report));
        assert_eq!(report.grammar_errors, []);

        // Invalid ellipsoids: the semi-major axis, and the flattening.
        for ellipsoid in ["0,298.257223563", "6378137,-1"] {
            let text = format!(
                "GEOGCS[\"test\",\n    DATUM[\"test\",\n        SPHEROID[\"test\",{ellipsoid},\"unused\"]],\n    PRIMEM[\"Greenwich\",0],\n    UNIT[\"degree\",0.0174532925199433]]"
            );
            assert!(
                reader(catalog).read_with_report(&text).is_err(),
                "{ellipsoid}"
            );
        }
    });
}

// Upstream: test_c_api.cpp CApi.proj_as_wkt_check_db_use
#[test]
fn proj_as_wkt_check_db_use() {
    with_catalogs(|catalog| {
        let text = "GEOGCS[\"AGD66\",DATUM[\"Australian_Geodetic_Datum_1966\",SPHEROID[\"Australian National Spheroid\",6378160,298.25]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]]";
        let WktObject::Crs(crs) = reader(catalog).read_with_report(text).unwrap().value else {
            panic!("not a CRS");
        };
        assert_eq!(
            esri(catalog, &crs),
            "GEOGCS[\"GCS_Australian_1966\",DATUM[\"D_Australian_1966\",SPHEROID[\"Australian\",6378160.0,298.25]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]"
        );
    });
}

// No upstream test: the texts of upstream's `validateParameters`.
#[test]
fn parameter_problems_name_the_parameter() {
    with_catalogs(|catalog| {
        let text = r#"PROJCS["test",GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",31],PARAMETER["scale_factor",1],UNIT["metre",1]]"#;
        let report = reader(catalog).read_with_report(text).unwrap();
        assert_eq!(
            report.parameter_problems,
            [
                "Cannot find expected parameter Longitude of natural origin",
                "Cannot find expected parameter False easting",
                "Cannot find expected parameter False northing",
            ]
        );
    });
}
